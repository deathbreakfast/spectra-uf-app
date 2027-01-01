//! What the event explorer may do with each field of a table.
//!
//! [`explore_fields`] lists a table's fields with their [`FieldKind`] and whether they hold
//! personal data, so the explorer can offer operators that fit the type. Personal fields
//! filter only on whether they're set: [`personal_value_filter`] finds a filter that tests
//! a personal field's value, and the explore server functions refuse it. Charts grouped by
//! a personal field show stand-in labels in place of the stored values
//! ([`stand_in_aggregate`]).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use spectra_core::{
    EventAggregateResult, EventAggregationSpec, GridFilterModel, GridFilterOperator, SchemaRegistry,
};

use crate::dashboards::view::stand_in_labels;

/// Pivot column a capped pivot uses for the rest of its keys; it isn't a stored value.
const PIVOT_OTHER: &str = "(other)";

/// How a field's values compare.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldKind {
    /// Numbers: equal, more than, less than.
    Number,
    /// Text: equal, contains, starts with, ends with.
    Text,
    /// True or false.
    Bool,
}

impl FieldKind {
    /// Kind for a schema field's Rust type; `Option<T>` reads as `T`.
    #[must_use]
    pub fn of_rust_type(rust_type: &str) -> Self {
        let inner = rust_type
            .trim()
            .strip_prefix("Option<")
            .and_then(|t| t.strip_suffix('>'))
            .unwrap_or(rust_type)
            .trim();
        match inner {
            "i8" | "i16" | "i32" | "i64" | "i128" | "isize" | "u8" | "u16" | "u32" | "u64"
            | "u128" | "usize" | "f32" | "f64" => Self::Number,
            "bool" => Self::Bool,
            _ => Self::Text,
        }
    }
}

/// One field of an event table, as the explorer offers it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExploreField {
    /// Field name.
    pub name: String,
    /// How its values compare.
    pub kind: FieldKind,
    /// Whether it holds personal data. Rows show it as `***`, charts grouped by it show
    /// stand-in labels, and filters only test whether it's set.
    pub personal: bool,
}

/// The fields of `table` in schema order, or `None` when no schema by that name is
/// registered in this binary.
#[must_use]
pub fn explore_fields(table: &str) -> Option<Vec<ExploreField>> {
    SchemaRegistry::global().get_schema(table).map(|schema| {
        schema
            .fields
            .iter()
            .map(|f| ExploreField {
                name: f.name.clone(),
                kind: FieldKind::of_rust_type(&f.rust_type),
                personal: f.classification.pii,
            })
            .collect()
    })
}

/// The first field in `filter` that is personal and tested on its value rather than on
/// whether it's set.
#[must_use]
pub fn personal_value_filter(
    filter: &GridFilterModel,
    personal: &BTreeSet<String>,
) -> Option<String> {
    filter
        .items
        .iter()
        .find(|item| {
            personal.contains(&item.field)
                && !matches!(
                    item.operator,
                    GridFilterOperator::IsEmpty | GridFilterOperator::IsNotEmpty
                )
        })
        .map(|item| item.field.clone())
}

/// Whether `filter` asks for a text search on a table with personal fields.
///
/// Quick search matches against the whole row, personal values included, so its match counts would
/// let a caller probe those values one guess at a time.
pub fn personal_quick_search(filter: &GridFilterModel, personal: &BTreeSet<String>) -> bool {
    !personal.is_empty()
        && filter
            .quick_filter_values
            .iter()
            .any(|value| !value.trim().is_empty())
}

/// Replaces the values of personal group fields in `result` with stand-in labels
/// ("Customer 1", "Customer 2"), numbered by a hash salted with `salt`. Returns the fields
/// that were replaced.
///
/// Bar and Pie slices are relabeled when `spec.group_by_field` is personal; a Table's row
/// values and pivot columns when their field is. Time series carry no group values and are
/// left alone.
pub fn stand_in_aggregate(
    result: &mut EventAggregateResult,
    spec: &EventAggregationSpec,
    personal: &BTreeSet<String>,
    salt: &str,
) -> Vec<String> {
    let is_personal = |f: &Option<String>| f.as_ref().filter(|f| personal.contains(*f)).cloned();
    let mut replaced = Vec::new();
    match result {
        EventAggregateResult::TimeSeries { .. } => {}
        EventAggregateResult::Slices { slices, .. } => {
            if let Some(field) = is_personal(&spec.group_by_field) {
                let values: Vec<String> = slices.iter().map(|s| s.label.clone()).collect();
                for (slice, label) in slices
                    .iter_mut()
                    .zip(stand_in_labels(&field, &values, salt))
                {
                    slice.label = label;
                }
                replaced.push(field);
            }
        }
        EventAggregateResult::Pivot {
            row_fields,
            column_keys,
            rows,
            ..
        } => {
            for (i, field) in row_fields.iter().enumerate() {
                if !personal.contains(field) {
                    continue;
                }
                let values: Vec<String> = rows
                    .iter()
                    .map(|r| r.row_values.get(i).cloned().unwrap_or_default())
                    .collect();
                for (row, label) in rows.iter_mut().zip(stand_in_labels(field, &values, salt)) {
                    if let Some(slot) = row.row_values.get_mut(i) {
                        *slot = label;
                    }
                }
                replaced.push(field.clone());
            }
            if let Some(field) = is_personal(&spec.pivot_field) {
                let values: Vec<String> = column_keys
                    .iter()
                    .filter(|k| *k != PIVOT_OTHER)
                    .cloned()
                    .collect();
                let mut labels = stand_in_labels(&field, &values, salt).into_iter();
                for key in column_keys.iter_mut().filter(|k| *k != PIVOT_OTHER) {
                    if let Some(label) = labels.next() {
                        *key = label;
                    }
                }
                replaced.push(field);
            }
        }
    }
    replaced
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use spectra_core::{GridFilterItem, SliceDto};

    fn personal() -> BTreeSet<String> {
        BTreeSet::from(["customer_email".to_string()])
    }

    fn item(field: &str, operator: GridFilterOperator) -> GridFilterItem {
        GridFilterItem {
            field: field.into(),
            operator,
            value: json!("x"),
        }
    }

    #[test]
    fn rust_types_map_to_kinds_happy_path() {
        assert_eq!(FieldKind::of_rust_type("u64"), FieldKind::Number);
        assert_eq!(FieldKind::of_rust_type("Option<f64>"), FieldKind::Number);
        assert_eq!(FieldKind::of_rust_type("bool"), FieldKind::Bool);
        assert_eq!(FieldKind::of_rust_type("String"), FieldKind::Text);
        assert_eq!(FieldKind::of_rust_type("Vec<u8>"), FieldKind::Text);
    }

    #[test]
    fn presence_filters_on_personal_fields_pass_happy_path() {
        let filter = GridFilterModel {
            items: vec![
                item("customer_email", GridFilterOperator::IsNotEmpty),
                item("customer_email", GridFilterOperator::IsEmpty),
                item("status", GridFilterOperator::Equals),
            ],
            ..GridFilterModel::default()
        };
        assert_eq!(personal_value_filter(&filter, &personal()), None);
    }

    #[test]
    fn value_filter_on_personal_field_is_found_sad_path() {
        let filter = GridFilterModel {
            items: vec![
                item("status", GridFilterOperator::Equals),
                item("customer_email", GridFilterOperator::Contains),
            ],
            ..GridFilterModel::default()
        };
        assert_eq!(
            personal_value_filter(&filter, &personal()).as_deref(),
            Some("customer_email")
        );
    }

    #[test]
    fn quick_search_without_personal_fields_passes_happy_path() {
        let filter = GridFilterModel {
            quick_filter_values: vec!["disk".into()],
            ..GridFilterModel::default()
        };
        assert!(!personal_quick_search(&filter, &BTreeSet::new()));
        let blank = GridFilterModel {
            quick_filter_values: vec![" ".into()],
            ..GridFilterModel::default()
        };
        assert!(!personal_quick_search(&blank, &personal()));
    }

    #[test]
    fn quick_search_on_table_with_personal_fields_is_found_sad_path() {
        let filter = GridFilterModel {
            quick_filter_values: vec!["ines@example".into()],
            ..GridFilterModel::default()
        };
        assert!(personal_quick_search(&filter, &personal()));
    }

    fn spec(group: Option<&str>, rows: &[&str], pivot: Option<&str>) -> EventAggregationSpec {
        EventAggregationSpec {
            group_by_field: group.map(Into::into),
            row_fields: rows.iter().map(|r| (*r).to_string()).collect(),
            pivot_field: pivot.map(Into::into),
            ..EventAggregationSpec::default()
        }
    }

    fn slices(labels: &[&str]) -> EventAggregateResult {
        EventAggregateResult::Slices {
            slices: labels
                .iter()
                .map(|l| SliceDto {
                    label: (*l).into(),
                    value: 1.0,
                })
                .collect(),
            headline: Vec::new(),
        }
    }

    fn labels(result: &EventAggregateResult) -> Vec<String> {
        match result {
            EventAggregateResult::Slices { slices, .. } => {
                slices.iter().map(|s| s.label.clone()).collect()
            }
            _ => Vec::new(),
        }
    }

    #[test]
    fn personal_group_slices_become_stand_ins_happy_path() {
        let mut result = slices(&["ines@example.com", "rosa@example.com"]);
        let replaced = stand_in_aggregate(
            &mut result,
            &spec(Some("customer_email"), &[], None),
            &personal(),
            "q1",
        );
        assert_eq!(replaced, vec!["customer_email".to_string()]);
        let got = labels(&result);
        assert_eq!(got.len(), 2);
        assert!(got.iter().all(|l| l.starts_with("Customer ")), "{got:?}");
        assert!(!got.iter().any(|l| l.contains('@')));
    }

    #[test]
    fn plain_group_keeps_its_values_sad_path() {
        let mut result = slices(&["paid", "failed"]);
        let replaced = stand_in_aggregate(
            &mut result,
            &spec(Some("status"), &[], None),
            &personal(),
            "q1",
        );
        assert_eq!(replaced, Vec::<String>::new());
        assert_eq!(labels(&result), vec!["paid", "failed"]);
    }

    #[test]
    fn personal_pivot_rows_and_columns_become_stand_ins_happy_path() {
        // The row type isn't exported, so build the pivot the way it arrives over the wire.
        let mut result: EventAggregateResult = serde_json::from_value(json!({
            "Pivot": {
                "row_fields": ["customer_email", "region"],
                "column_keys": ["ines@example.com", PIVOT_OTHER],
                "rows": [{"row_values": ["rosa@example.com", "eu-west"], "cells": [1.0, 2.0]}],
                "headline": [],
            }
        }))
        .unwrap();
        let replaced = stand_in_aggregate(
            &mut result,
            &spec(None, &["customer_email", "region"], Some("customer_email")),
            &personal(),
            "q1",
        );
        assert_eq!(replaced.len(), 2);
        let EventAggregateResult::Pivot {
            column_keys, rows, ..
        } = result
        else {
            panic!("pivot expected");
        };
        assert!(column_keys[0].starts_with("Customer "));
        assert_eq!(column_keys[1], PIVOT_OTHER);
        assert!(rows[0].row_values[0].starts_with("Customer "));
        assert_eq!(rows[0].row_values[1], "eu-west");
    }
}

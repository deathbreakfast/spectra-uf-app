//! Map query-link filters and server-paging filter queries onto Spectra [`GridFilterModel`].

use orbital_datatable::{DataValue, FilterOperator};
use orbital_paging::{FilterLogicWire, FilterQuery};
use serde_json::json;
use spectra_backend::{FilterOp, LinkFilter};
use spectra_core::{GridFilterItem, GridFilterModel, GridFilterOperator, GridLogicOperator};

/// Spectra grid filter items for a query link's filters, all of which must match.
///
/// Ordered comparisons send a number when the value reads as one, since remote backends
/// compare those numerically; presence tests send no value.
#[must_use]
pub fn link_filters_to_grid(filters: &[LinkFilter]) -> GridFilterModel {
    GridFilterModel {
        items: filters.iter().map(link_filter_to_grid_item).collect(),
        logic_operator: GridLogicOperator::And,
        quick_filter_values: Vec::new(),
    }
}

fn link_filter_to_grid_item(filter: &LinkFilter) -> GridFilterItem {
    let operator = match filter.op {
        FilterOp::Eq => GridFilterOperator::Equals,
        FilterOp::Ne => GridFilterOperator::DoesNotEqual,
        FilterOp::Contains => GridFilterOperator::Contains,
        FilterOp::Gt => GridFilterOperator::GreaterThan,
        FilterOp::Lt => GridFilterOperator::LessThan,
        FilterOp::Ge => GridFilterOperator::GreaterThanOrEqual,
        FilterOp::Le => GridFilterOperator::LessThanOrEqual,
        FilterOp::Starts => GridFilterOperator::StartsWith,
        FilterOp::Ends => GridFilterOperator::EndsWith,
        FilterOp::Empty => GridFilterOperator::IsEmpty,
        FilterOp::NotEmpty => GridFilterOperator::IsNotEmpty,
    };
    let value = match filter.op {
        FilterOp::Empty | FilterOp::NotEmpty => json!(null),
        FilterOp::Gt | FilterOp::Lt | FilterOp::Ge | FilterOp::Le => filter
            .value
            .trim()
            .parse::<f64>()
            .map_or_else(|_| json!(filter.value), |n| json!(n)),
        _ => json!(filter.value),
    };
    GridFilterItem {
        field: filter.field.clone(),
        operator,
        value,
    }
}

/// Convert a server-paging [`FilterQuery`] into a Spectra grid filter.
///
/// Rules with an unknown wire operator, or one Spectra cannot express, are dropped.
#[must_use]
pub fn filter_query_to_grid(query: &FilterQuery) -> GridFilterModel {
    GridFilterModel {
        items: query
            .items
            .iter()
            .filter_map(|rule| {
                Some(GridFilterItem {
                    field: rule.field.clone(),
                    operator: map_operator(operator_from_wire(&rule.operator)?)?,
                    value: data_value_to_json(&rule.value),
                })
            })
            .collect(),
        logic_operator: match query.logic {
            FilterLogicWire::And => GridLogicOperator::And,
            FilterLogicWire::Or => GridLogicOperator::Or,
        },
        quick_filter_values: Vec::new(),
    }
}

/// Wire names match `orbital_datatable`'s server query encoding, which is crate-private.
fn operator_from_wire(value: &str) -> Option<FilterOperator> {
    Some(match value {
        "is_empty" => FilterOperator::IsEmpty,
        "is_not_empty" => FilterOperator::IsNotEmpty,
        "contains" => FilterOperator::Contains,
        "not_contains" => FilterOperator::NotContains,
        "equals" => FilterOperator::Equals,
        "not_equals" => FilterOperator::NotEquals,
        "starts_with" => FilterOperator::StartsWith,
        "ends_with" => FilterOperator::EndsWith,
        "greater_than" => FilterOperator::GreaterThan,
        "greater_than_or_equal" => FilterOperator::GreaterThanOrEqual,
        "less_than" => FilterOperator::LessThan,
        "less_than_or_equal" => FilterOperator::LessThanOrEqual,
        "is" => FilterOperator::Is,
        "is_not" => FilterOperator::IsNot,
        _ => return None,
    })
}

const fn map_operator(op: FilterOperator) -> Option<GridFilterOperator> {
    Some(match op {
        FilterOperator::Equals | FilterOperator::Is => GridFilterOperator::Equals,
        FilterOperator::NotEquals | FilterOperator::IsNot => GridFilterOperator::DoesNotEqual,
        // Spectra grid model has no NotContains; skip until core grows the op.
        FilterOperator::NotContains => return None,
        FilterOperator::Contains => GridFilterOperator::Contains,
        FilterOperator::StartsWith => GridFilterOperator::StartsWith,
        FilterOperator::EndsWith => GridFilterOperator::EndsWith,
        FilterOperator::IsEmpty => GridFilterOperator::IsEmpty,
        FilterOperator::IsNotEmpty => GridFilterOperator::IsNotEmpty,
        FilterOperator::GreaterThan => GridFilterOperator::GreaterThan,
        FilterOperator::GreaterThanOrEqual => GridFilterOperator::GreaterThanOrEqual,
        FilterOperator::LessThan => GridFilterOperator::LessThan,
        FilterOperator::LessThanOrEqual => GridFilterOperator::LessThanOrEqual,
    })
}

fn data_value_to_json(value: &DataValue) -> serde_json::Value {
    match value {
        DataValue::Text(s) | DataValue::Category(s) => json!(s),
        DataValue::Number(n) => json!(n),
        DataValue::Bool(b) => json!(b),
        DataValue::Date(d) => json!(d.to_string()),
        DataValue::Null => json!(null),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(field: &str, op: FilterOp, value: &str) -> LinkFilter {
        LinkFilter {
            field: field.into(),
            op,
            value: value.into(),
        }
    }

    #[test]
    fn link_filters_map_every_operator_happy_path() {
        let grid = link_filters_to_grid(
            &FilterOp::ALL
                .into_iter()
                .map(|op| link("status", op, "failed"))
                .collect::<Vec<_>>(),
        );
        assert_eq!(grid.items.len(), FilterOp::ALL.len());
        assert!(matches!(grid.logic_operator, GridLogicOperator::And));
        assert!(matches!(grid.items[0].operator, GridFilterOperator::Equals));
        assert_eq!(grid.items[0].value, json!("failed"));
    }

    #[test]
    fn ordered_filters_send_numbers_and_presence_sends_nothing_happy_path() {
        let grid = link_filters_to_grid(&[
            link("amount_cents", FilterOp::Gt, " 20000 "),
            link("customer_email", FilterOp::NotEmpty, ""),
        ]);
        assert_eq!(grid.items[0].value, json!(20000.0));
        assert!(matches!(
            grid.items[1].operator,
            GridFilterOperator::IsNotEmpty
        ));
        assert_eq!(grid.items[1].value, json!(null));
    }

    #[test]
    fn ordered_filter_on_text_keeps_the_text_sad_path() {
        let grid = link_filters_to_grid(&[link("region", FilterOp::Lt, "m")]);
        assert_eq!(grid.items[0].value, json!("m"));
    }

    #[test]
    fn filter_query_maps_wire_operators_happy_path() {
        let query = FilterQuery {
            items: vec![orbital_paging::FilterRuleParam {
                field: "severity".into(),
                operator: "equals".into(),
                value: DataValue::Text("warn".into()),
            }],
            logic: FilterLogicWire::Or,
        };
        let grid = filter_query_to_grid(&query);
        assert_eq!(grid.items.len(), 1);
        assert!(matches!(grid.items[0].operator, GridFilterOperator::Equals));
        assert_eq!(grid.items[0].value, json!("warn"));
        assert!(matches!(grid.logic_operator, GridLogicOperator::Or));
    }

    #[test]
    fn filter_query_drops_unknown_and_unsupported_operators_sad_path() {
        let rule = |operator: &str| orbital_paging::FilterRuleParam {
            field: "message".into(),
            operator: operator.into(),
            value: DataValue::Text("x".into()),
        };
        let query = FilterQuery {
            items: vec![rule("regex"), rule("not_contains")],
            logic: FilterLogicWire::And,
        };
        assert_eq!(filter_query_to_grid(&query).items.len(), 0);
    }
}

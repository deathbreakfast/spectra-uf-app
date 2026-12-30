//! How personal fields are hidden: masked table cells and stand-in chart labels.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use spectra_core::{SchemaRegistry, PII_MASK};

/// Personal (PII) fields in a registered schema.
#[must_use]
pub fn pii_fields(source: &str) -> BTreeSet<String> {
    SchemaRegistry::global()
        .get_schema(source)
        .map_or_else(BTreeSet::new, |schema| {
            schema
                .fields
                .iter()
                .filter(|f| f.classification.pii)
                .map(|f| f.name.clone())
                .collect()
        })
}

/// The noun a stand-in label uses for a personal field: `customer_id` reads as "Customer".
#[must_use]
pub fn stand_in_noun(field: &str) -> String {
    let base = ["_id", "_email", "_name", "_ip", "_phone"]
        .iter()
        .find_map(|suffix| field.strip_suffix(suffix))
        .unwrap_or(field);
    let words = base.replace(['_', '-'], " ");
    let mut chars = words.trim().chars();
    chars.next().map_or_else(
        || "Value".to_string(),
        |first| first.to_uppercase().chain(chars).collect(),
    )
}

fn salted_hash(salt: &str, value: &str) -> u64 {
    // FNV-1a: fixed across builds and processes, unlike `DefaultHasher`.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in salt.bytes().chain([0]).chain(value.bytes()) {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// Stand-in labels for the values of a personal field in one panel: "Customer 1",
/// "Customer 2" and so on, one per distinct value, returned in the order of `values`.
///
/// Numbers come from a hash salted with the panel id, so the same value gets the same label
/// every time the panel loads, two panels number the same values differently, and the
/// numbering says nothing about the real values' order.
///
/// TODO(spc2-03): use spectra-core's stand-in labels once they land.
#[must_use]
pub fn stand_in_labels(field: &str, values: &[String], panel_salt: &str) -> Vec<String> {
    let noun = stand_in_noun(field);
    let mut distinct: Vec<&String> = values.iter().collect::<BTreeSet<_>>().into_iter().collect();
    distinct.sort_by_key(|v| (salted_hash(panel_salt, v), *v));
    let numbers: BTreeMap<&String, usize> = distinct
        .into_iter()
        .enumerate()
        .map(|(i, v)| (v, i + 1))
        .collect();
    values
        .iter()
        .map(|v| format!("{noun} {}", numbers[v]))
        .collect()
}

/// A table panel's rows as display text, with personal fields replaced by
/// [`PII_MASK`]. Returns the rows and the columns that were masked.
#[must_use]
pub fn mask_rows(
    columns: &[String],
    rows: &[Value],
    pii: &BTreeSet<String>,
) -> (Vec<Vec<String>>, Vec<String>) {
    let masked: Vec<String> = columns
        .iter()
        .filter(|c| pii.contains(*c))
        .cloned()
        .collect();
    let text = rows
        .iter()
        .map(|row| {
            columns
                .iter()
                .map(|c| {
                    if pii.contains(c) {
                        return PII_MASK.to_string();
                    }
                    match row.get(c) {
                        None | Some(Value::Null) => String::new(),
                        Some(Value::String(s)) => s.clone(),
                        Some(other) => other.to_string(),
                    }
                })
                .collect()
        })
        .collect();
    (text, masked)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn stand_in_labels_are_stable_distinct_and_salted() {
        let values: Vec<String> = ["alice", "bob", "alice", "carol"]
            .map(String::from)
            .to_vec();
        let a = stand_in_labels("customer_id", &values, "p1");
        assert_eq!(a, stand_in_labels("customer_id", &values, "p1"));
        assert_eq!(a[0], a[2]);
        let distinct: BTreeSet<&String> = a.iter().collect();
        assert_eq!(distinct.len(), 3);
        assert!(a.iter().all(|l| l.starts_with("Customer ")));
        assert!(!a.iter().any(|l| l.contains("alice")));
        let other_salts: Vec<Vec<String>> = (0..8)
            .map(|i| stand_in_labels("customer_id", &values, &format!("panel-{i}")))
            .collect();
        assert!(other_salts.iter().any(|labels| *labels != a));
    }

    #[test]
    fn stand_in_noun_reads_like_a_word() {
        assert_eq!(stand_in_noun("customer_id"), "Customer");
        assert_eq!(stand_in_noun("user_email"), "User");
        assert_eq!(stand_in_noun("shipping_address"), "Shipping address");
        assert_eq!(stand_in_noun("_id"), "Value");
    }

    #[test]
    fn mask_rows_hides_personal_columns() {
        let columns = vec!["id".to_string(), "email".to_string(), "n".to_string()];
        let rows = vec![json!({"id": "r1", "email": "a@b.c", "n": 3})];
        let pii = BTreeSet::from(["email".to_string()]);
        let (text, masked) = mask_rows(&columns, &rows, &pii);
        assert_eq!(
            text,
            vec![vec![
                "r1".to_string(),
                PII_MASK.to_string(),
                "3".to_string()
            ]]
        );
        assert_eq!(masked, ["email"]);
    }
}

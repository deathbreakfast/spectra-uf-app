//! The toolbar state kept in the URL: the time range, filters and variable values.

use std::collections::BTreeMap;

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::dashboards::model::{DashboardFilter, FilterOp, Variable, Window};
use crate::encode_ops_path_segment;

/// The dashboard-wide time range picked in the toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RangeChoice {
    /// The last hour.
    #[default]
    LastHour,
    /// The last six hours.
    Last6Hours,
    /// The last 24 hours.
    Last24Hours,
    /// The last seven days.
    Last7Days,
    /// A fixed range.
    Custom {
        /// Start of the range.
        from: DateTime<Utc>,
        /// End of the range.
        to: DateTime<Utc>,
    },
}

impl RangeChoice {
    /// The relative ranges, in toolbar order.
    pub const PRESETS: [Self; 4] = [
        Self::LastHour,
        Self::Last6Hours,
        Self::Last24Hours,
        Self::Last7Days,
    ];

    /// Value written to the `range` query parameter.
    #[must_use]
    pub const fn key(&self) -> &'static str {
        match self {
            Self::LastHour => "1h",
            Self::Last6Hours => "6h",
            Self::Last24Hours => "24h",
            Self::Last7Days => "7d",
            Self::Custom { .. } => "custom",
        }
    }

    /// Toolbar label.
    #[must_use]
    pub const fn label(&self) -> &'static str {
        match self {
            Self::LastHour => "Last hour",
            Self::Last6Hours => "Last 6 hours",
            Self::Last24Hours => "Last 24 hours",
            Self::Last7Days => "Last 7 days",
            Self::Custom { .. } => "Custom range",
        }
    }

    /// The preset with this `range` key.
    #[must_use]
    pub fn preset(key: &str) -> Option<Self> {
        Self::PRESETS.into_iter().find(|p| p.key() == key)
    }

    /// The window panels query unless they keep their own.
    #[must_use]
    pub const fn window(&self) -> Window {
        let secs = match self {
            Self::LastHour => 3_600,
            Self::Last6Hours => 6 * 3_600,
            Self::Last24Hours => 24 * 3_600,
            Self::Last7Days => 7 * 24 * 3_600,
            Self::Custom { from, to } => {
                return Window::Absolute {
                    from: *from,
                    to: *to,
                }
            }
        };
        Window::Relative { secs }
    }
}

/// Toolbar state for one dashboard view: range, variable values and filters.
///
/// It round-trips through the URL query (`range`, `from`, `to`, `var.<name>`, and a repeated
/// `f=field:op:value`), so a copied link opens the dashboard as it was seen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ViewState {
    /// Dashboard-wide range.
    pub range: RangeChoice,
    /// Variable values picked in the toolbar, by variable name. A missing name uses the
    /// variable's default; an empty value means all values.
    pub variables: BTreeMap<String, String>,
    /// Filters picked in the toolbar. `None` uses the dashboard's saved filters.
    pub filters: Option<Vec<DashboardFilter>>,
}

impl ViewState {
    /// Read the state from decoded query pairs. Unknown keys and malformed values are skipped.
    #[must_use]
    pub fn from_query<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut state = Self::default();
        let mut from = None;
        let mut to = None;
        let mut custom = false;
        for (key, value) in pairs {
            match key {
                "range" if value == "custom" => custom = true,
                "range" => {
                    if let Some(preset) = RangeChoice::preset(value) {
                        state.range = preset;
                    }
                }
                "from" => from = DateTime::parse_from_rfc3339(value).ok(),
                "to" => to = DateTime::parse_from_rfc3339(value).ok(),
                "f" => {
                    let filters = state.filters.get_or_insert_with(Vec::new);
                    if let Some(filter) = parse_filter(value) {
                        filters.push(filter);
                    }
                }
                _ => {
                    if let Some(name) = key.strip_prefix("var.") {
                        state.variables.insert(name.to_string(), value.to_string());
                    }
                }
            }
        }
        if custom {
            if let (Some(from), Some(to)) = (from, to) {
                let (from, to) = (from.with_timezone(&Utc), to.with_timezone(&Utc));
                if from < to {
                    state.range = RangeChoice::Custom { from, to };
                }
            }
        }
        state
    }

    /// The query string for this state, without the leading `?`. The default range is left
    /// out; an empty filter list is written as a bare `f=` so it overrides saved filters.
    #[must_use]
    pub fn to_query(&self) -> String {
        let mut parts = Vec::new();
        match self.range {
            RangeChoice::LastHour => {}
            RangeChoice::Custom { from, to } => {
                parts.push("range=custom".to_string());
                parts.push(format!(
                    "from={}",
                    encode_ops_path_segment(&from.to_rfc3339())
                ));
                parts.push(format!("to={}", encode_ops_path_segment(&to.to_rfc3339())));
            }
            other => parts.push(format!("range={}", other.key())),
        }
        for (name, value) in &self.variables {
            parts.push(format!(
                "var.{}={}",
                encode_ops_path_segment(name),
                encode_ops_path_segment(value)
            ));
        }
        match &self.filters {
            None => {}
            Some(filters) if filters.is_empty() => parts.push("f=".to_string()),
            Some(filters) => {
                for f in filters {
                    parts.push(format!("f={}", encode_ops_path_segment(&format_filter(f))));
                }
            }
        }
        parts.join("&")
    }

    /// The filters in effect: the toolbar's, or the dashboard's saved ones.
    #[must_use]
    pub fn filters_or<'a>(&'a self, saved: &'a [DashboardFilter]) -> &'a [DashboardFilter] {
        self.filters.as_deref().unwrap_or(saved)
    }

    /// Each variable's value in effect, by variable name. Variables set to all values are
    /// left out.
    #[must_use]
    pub fn variable_values(&self, variables: &[Variable]) -> BTreeMap<String, String> {
        variables
            .iter()
            .filter_map(|var| {
                let value = self
                    .variables
                    .get(&var.name)
                    .cloned()
                    .or_else(|| var.default.clone())?;
                (!value.is_empty()).then(|| (var.name.clone(), value))
            })
            .collect()
    }
}

/// Short name of a filter operator in the URL.
#[must_use]
pub const fn filter_op_key(op: FilterOp) -> &'static str {
    match op {
        FilterOp::Eq => "eq",
        FilterOp::Ne => "ne",
        FilterOp::Contains => "contains",
        FilterOp::Gt => "gt",
        FilterOp::Lt => "lt",
    }
}

/// The symbol shown on a filter tag.
#[must_use]
pub const fn filter_op_symbol(op: FilterOp) -> &'static str {
    match op {
        FilterOp::Eq => "=",
        FilterOp::Ne => "≠",
        FilterOp::Contains => "contains",
        FilterOp::Gt => ">",
        FilterOp::Lt => "<",
    }
}

/// Every filter operator, in picker order.
pub const FILTER_OPS: [FilterOp; 5] = [
    FilterOp::Eq,
    FilterOp::Ne,
    FilterOp::Contains,
    FilterOp::Gt,
    FilterOp::Lt,
];

/// `field:op:value`, as written to the `f` query parameter.
#[must_use]
pub fn format_filter(filter: &DashboardFilter) -> String {
    format!(
        "{}:{}:{}",
        filter.field,
        filter_op_key(filter.op),
        filter.value
    )
}

/// Parse `field:op:value`. The value may itself contain `:`.
#[must_use]
pub fn parse_filter(raw: &str) -> Option<DashboardFilter> {
    let mut parts = raw.splitn(3, ':');
    let field = parts.next()?.trim();
    let op = parts.next()?;
    let value = parts.next()?;
    let op = FILTER_OPS.into_iter().find(|o| filter_op_key(*o) == op)?;
    (!field.is_empty()).then(|| DashboardFilter {
        field: field.to_string(),
        op,
        value: value.to_string(),
    })
}

/// Start and end of `window`, ending at `now` for relative windows.
#[must_use]
pub fn window_bounds(window: Window, now: DateTime<Utc>) -> (DateTime<Utc>, DateTime<Utc>) {
    match window {
        Window::Relative { secs } => (
            now - Duration::seconds(i64::try_from(secs).unwrap_or(i64::MAX / 1_000)),
            now,
        ),
        Window::Absolute { from, to } => (from, to),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dashboards::view::test_support::*;

    #[test]
    fn view_state_round_trips_through_the_query() {
        let state = ViewState {
            range: RangeChoice::Last6Hours,
            variables: BTreeMap::from([("host".into(), "web 1".into())]),
            filters: Some(vec![DashboardFilter {
                field: "path".into(),
                op: FilterOp::Contains,
                value: "a:b/c".into(),
            }]),
        };
        let query = state.to_query();
        assert_eq!(
            query,
            "range=6h&var.host=web%201&f=path%3Acontains%3Aa%3Ab%2Fc"
        );
        let decoded = [
            ("range", "6h"),
            ("var.host", "web 1"),
            ("f", "path:contains:a:b/c"),
        ];
        assert_eq!(ViewState::from_query(decoded), state);
    }

    #[test]
    fn custom_range_needs_both_ends_in_order() {
        let from = "2026-11-20T00:00:00+00:00";
        let to = "2026-11-21T00:00:00+00:00";
        let state = ViewState::from_query([("range", "custom"), ("from", from), ("to", to)]);
        assert!(matches!(state.range, RangeChoice::Custom { .. }));
        let back = ViewState::from_query([("range", "custom"), ("from", to), ("to", from)]);
        assert_eq!(back.range, RangeChoice::LastHour);
        let half = ViewState::from_query([("range", "custom"), ("from", from)]);
        assert_eq!(half.range, RangeChoice::LastHour);
    }

    #[test]
    fn bare_f_clears_saved_filters_and_no_f_keeps_them() {
        let d = dashboard(Vec::new());
        assert_eq!(
            ViewState::default().filters_or(&d.filters),
            d.filters.as_slice()
        );
        let cleared = ViewState::from_query([("f", "")]);
        assert_eq!(cleared.filters_or(&d.filters), []);
        assert_eq!(cleared.to_query(), "f=");
    }

    #[test]
    fn malformed_query_values_are_skipped() {
        let state = ViewState::from_query([
            ("range", "3w"),
            ("f", "status:like:5"),
            ("f", ":eq:1"),
            ("other", "x"),
        ]);
        assert_eq!(state.range, RangeChoice::LastHour);
        assert_eq!(state.filters, Some(Vec::new()));
    }

    #[test]
    fn variable_values_fall_back_to_defaults_and_drop_all() {
        let mut d = dashboard(Vec::new());
        d.variables[0].default = Some("web-1".into());
        assert_eq!(
            ViewState::default().variable_values(&d.variables),
            BTreeMap::from([("host".into(), "web-1".into())])
        );
        let all = ViewState::from_query([("var.host", "")]);
        assert!(all.variable_values(&d.variables).is_empty());
    }
}

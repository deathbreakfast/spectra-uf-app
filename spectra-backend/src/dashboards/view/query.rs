//! The query behind each panel: effective filters, the aggregate, row and metric requests,
//! captions and explore links.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Utc};
use serde_json::Value;
use spectra_core::{
    EventAggregateRequest, EventAggregationSpec, EventExploreView, EventMeasure, EventQuery,
    GridFilterItem, GridFilterModel, GridFilterOperator, GridLogicOperator, GridPaginationModel,
    GridSortDirection, GridSortItem, LabelMatcher, MetricAggregation, MetricsQuery, SchemaRegistry,
};

use crate::dashboards::model::{
    ChartKind, Dashboard, DashboardFilter, FilterOp, Panel, PanelSource, Variable, Window,
    MAX_TABLE_PANEL_ROWS,
};
use crate::{encode_ops_path_segment, spectra_metric_explore_path, spectra_schema_explore_path};

use super::state::{format_filter, window_bounds};

/// Default row limit for a table panel saved without [`crate::dashboards::TableOpts`].
pub const DEFAULT_TABLE_PANEL_ROWS: u32 = 20;

/// The table or metric a panel reads; `None` for text.
#[must_use]
pub fn panel_source_name(panel: &Panel) -> Option<&str> {
    match &panel.source {
        PanelSource::Metric { metric } => Some(metric),
        PanelSource::EventTable { table } => Some(table),
        _ => None,
    }
}

/// Every `spectra.query.*` permission the dashboard's panels need that `can_query` says the
/// viewer lacks. Text panels need none.
pub fn missing_query_permissions(
    dashboard: &Dashboard,
    mut can_query: impl FnMut(&str) -> bool,
) -> BTreeSet<String> {
    let needed: BTreeSet<String> = dashboard
        .sections
        .iter()
        .flat_map(|s| &s.panels)
        .filter_map(Panel::required_query_permission)
        .collect();
    needed.into_iter().filter(|p| !can_query(p)).collect()
}

/// Field names in a registered schema, or `None` when the binary doesn't know the schema.
#[must_use]
pub fn source_fields(source: &str) -> Option<Vec<String>> {
    SchemaRegistry::global()
        .get_schema(source)
        .map(|schema| schema.fields.iter().map(|f| f.name.clone()).collect())
}

fn has_field(fields: Option<&[String]>, field: &str) -> bool {
    field == "ts" || fields.is_none_or(|fields| fields.iter().any(|f| f == field))
}

/// Names of the variables whose field the panel's source doesn't have, given the source's
/// fields (`None` when unknown, which counts as having every field). Text panels have none.
#[must_use]
pub fn missing_variable_fields(
    panel: &Panel,
    variables: &[Variable],
    fields: Option<&[String]>,
) -> Vec<String> {
    if panel_source_name(panel).is_none() {
        return Vec::new();
    }
    variables
        .iter()
        .filter(|v| !has_field(fields, &v.field))
        .map(|v| v.name.clone())
        .collect()
}

/// Most values a variable's Select offers from the data.
pub const MAX_VARIABLE_VALUES: u32 = 100;

/// The event tables a variable's values come from.
///
/// That is every event-table panel source whose schema has `field`, minus those where
/// `field` is personal. `fields_of` gives a source's fields (`None` when unknown, which
/// counts as not having the field) and `pii_of` its personal fields. Each table appears
/// once, in name order.
#[must_use]
pub fn variable_value_sources(
    dashboard: &Dashboard,
    field: &str,
    fields_of: impl Fn(&str) -> Option<Vec<String>>,
    pii_of: impl Fn(&str) -> BTreeSet<String>,
) -> Vec<String> {
    let tables: BTreeSet<&str> = dashboard
        .sections
        .iter()
        .flat_map(|s| &s.panels)
        .filter_map(|panel| match &panel.source {
            PanelSource::EventTable { table } => Some(table.as_str()),
            _ => None,
        })
        .collect();
    tables
        .into_iter()
        .filter(|table| fields_of(table).is_some_and(|fields| fields.iter().any(|f| f == field)))
        .filter(|table| !pii_of(table).contains(field))
        .map(str::to_string)
        .collect()
}

/// The aggregate that lists the values of `field` in `table` over `window`: a count grouped
/// by the field, which returns one slice per value.
#[must_use]
pub fn variable_values_request(
    table: &str,
    field: &str,
    window: Window,
    now: DateTime<Utc>,
) -> EventAggregateRequest {
    let (start, end) = window_bounds(window, now);
    let window_secs = u64::try_from((end - start).num_seconds()).unwrap_or(0);
    EventAggregateRequest {
        table: table.to_string(),
        start,
        end,
        partition: None,
        filter: GridFilterModel::default(),
        view: EventExploreView::BarChart,
        aggregation: EventAggregationSpec {
            measure: EventMeasure::Count,
            measure_field: None,
            time_bucket_secs: Some(bucket_secs(None, window_secs)),
            group_by_field: Some(field.to_string()),
            row_fields: Vec::new(),
            pivot_field: None,
        },
    }
}

/// Distinct, non-empty values from several sources' slice labels, sorted and capped at
/// [`MAX_VARIABLE_VALUES`].
#[must_use]
pub fn merge_variable_values(labels: impl IntoIterator<Item = String>) -> Vec<String> {
    labels
        .into_iter()
        .filter(|label| !label.trim().is_empty())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .take(MAX_VARIABLE_VALUES as usize)
        .collect()
}

/// The filters one panel queries with.
///
/// That is the dashboard's filters (or the toolbar's), one equality filter per variable
/// value, then the panel's own. Dashboard filters and variables on a field the source
/// doesn't have are skipped rather than emptying the panel.
#[must_use]
pub fn effective_filters(
    panel: &Panel,
    variables: &[Variable],
    dashboard_filters: &[DashboardFilter],
    variable_values: &BTreeMap<String, String>,
    fields: Option<&[String]>,
) -> Vec<DashboardFilter> {
    let mut out: Vec<DashboardFilter> = dashboard_filters
        .iter()
        .filter(|f| has_field(fields, &f.field))
        .cloned()
        .collect();
    for var in variables {
        if let Some(value) = variable_values.get(&var.name) {
            if has_field(fields, &var.field) {
                out.push(DashboardFilter {
                    field: var.field.clone(),
                    op: FilterOp::Eq,
                    value: value.clone(),
                });
            }
        }
    }
    out.extend(panel.filters.iter().cloned());
    out
}

fn filter_value(op: FilterOp, raw: &str) -> Value {
    if matches!(op, FilterOp::Gt | FilterOp::Lt) {
        if let Ok(n) = raw.parse::<i64>() {
            return Value::from(n);
        }
        if let Ok(n) = raw.parse::<f64>() {
            return Value::from(n);
        }
    }
    Value::String(raw.to_string())
}

/// The explorer's filter model for `filters`, all joined with AND.
#[must_use]
pub fn to_grid_filter(filters: &[DashboardFilter]) -> GridFilterModel {
    GridFilterModel {
        items: filters
            .iter()
            .map(|f| GridFilterItem {
                field: f.field.clone(),
                operator: match f.op {
                    FilterOp::Eq => GridFilterOperator::Equals,
                    FilterOp::Ne => GridFilterOperator::DoesNotEqual,
                    FilterOp::Contains => GridFilterOperator::Contains,
                    FilterOp::Gt => GridFilterOperator::GreaterThan,
                    FilterOp::Lt => GridFilterOperator::LessThan,
                },
                value: filter_value(f.op, &f.value),
            })
            .collect(),
        logic_operator: GridLogicOperator::And,
        quick_filter_values: Vec::new(),
    }
}

/// The measure written as `count` or `sum(field)`. Anything else counts.
#[must_use]
pub fn parse_measure(measure: Option<&str>) -> (EventMeasure, Option<String>) {
    measure
        .map(str::trim)
        .and_then(|m| m.strip_prefix("sum(")?.strip_suffix(')'))
        .map(str::trim)
        .filter(|f| !f.is_empty())
        .map_or((EventMeasure::Count, None), |field| {
            (EventMeasure::Sum, Some(field.to_string()))
        })
}

/// Bucket length in seconds: the panel's (`30s`, `5m`, `1h`, `1d`), or one picked from the
/// window's length.
#[must_use]
pub fn bucket_secs(bucket: Option<&str>, window_secs: u64) -> u64 {
    let parsed = bucket.map(str::trim).and_then(|b| {
        let (num, unit) = b.split_at(b.find(|c: char| !c.is_ascii_digit())?);
        let n: u64 = num.parse().ok()?;
        let scale = match unit {
            "s" => 1,
            "m" => 60,
            "h" => 3_600,
            "d" => 86_400,
            _ => return None,
        };
        (n > 0).then_some(n * scale)
    });
    parsed.unwrap_or(match window_secs {
        0..=3_600 => 60,
        3_601..=21_600 => 300,
        21_601..=86_400 => 900,
        _ => 3_600,
    })
}

/// The caption under a panel's title: the source and how it's measured, such as
/// `checkout_event · count by status`.
#[must_use]
pub fn panel_caption(panel: &Panel) -> String {
    let Some(source) = panel_source_name(panel) else {
        return "Text".to_string();
    };
    let how = match (&panel.source, panel.chart) {
        (_, ChartKind::Table) => "newest rows".to_string(),
        (PanelSource::Metric { .. }, _) => {
            panel.measure.clone().unwrap_or_else(|| "value".to_string())
        }
        _ => {
            let measure = panel.measure.clone().unwrap_or_else(|| "count".to_string());
            match panel.group_by.first() {
                Some(group) if matches!(panel.chart, ChartKind::Bar | ChartKind::Pie) => {
                    format!("{measure} by {group}")
                }
                _ => measure,
            }
        }
    };
    format!("{source} · {how}")
}

/// The aggregate query behind an event-table chart or single-stat panel.
#[must_use]
pub fn event_aggregate_request(
    panel: &Panel,
    table: &str,
    window: Window,
    now: DateTime<Utc>,
    filters: &[DashboardFilter],
) -> EventAggregateRequest {
    let (start, end) = window_bounds(window, now);
    let window_secs = u64::try_from((end - start).num_seconds()).unwrap_or(0);
    let (measure, measure_field) = parse_measure(panel.measure.as_deref());
    let (view, group_by_field) = match panel.chart {
        ChartKind::Bar => (EventExploreView::BarChart, panel.group_by.first().cloned()),
        ChartKind::Pie => (EventExploreView::PieChart, panel.group_by.first().cloned()),
        _ => (EventExploreView::TimeSeries, None),
    };
    EventAggregateRequest {
        table: table.to_string(),
        start,
        end,
        partition: None,
        filter: to_grid_filter(filters),
        view,
        aggregation: EventAggregationSpec {
            measure,
            measure_field,
            time_bucket_secs: Some(bucket_secs(panel.bucket.as_deref(), window_secs)),
            group_by_field,
            row_fields: Vec::new(),
            pivot_field: None,
        },
    }
}

/// The row query behind an event-table table panel: its sort (newest first by default) and
/// row limit.
#[must_use]
pub fn event_rows_query(
    panel: &Panel,
    table: &str,
    window: Window,
    now: DateTime<Utc>,
    filters: &[DashboardFilter],
) -> EventQuery {
    let (start, end) = window_bounds(window, now);
    let opts = panel.table.as_ref();
    let sort = opts.and_then(|t| t.sort.as_ref()).map_or_else(
        || GridSortItem {
            field: "ts".into(),
            sort: GridSortDirection::Desc,
        },
        |s| GridSortItem {
            field: s.column.clone(),
            sort: if s.descending {
                GridSortDirection::Desc
            } else {
                GridSortDirection::Asc
            },
        },
    );
    EventQuery {
        table: table.to_string(),
        start,
        end,
        partition: None,
        pagination: GridPaginationModel {
            page: 0,
            // The panel comes from the client, so clamp what `Dashboard::validate` would.
            page_size: opts
                .map_or(DEFAULT_TABLE_PANEL_ROWS, |t| t.limit)
                .clamp(1, MAX_TABLE_PANEL_ROWS),
        },
        sort: vec![sort],
        filter: to_grid_filter(filters),
    }
}

/// The metric query behind a metric panel. Equality filters become label matchers; other
/// operators have no metric equivalent and are skipped.
#[must_use]
pub fn metrics_query(
    panel: &Panel,
    metric: &str,
    window: Window,
    now: DateTime<Utc>,
    filters: &[DashboardFilter],
) -> MetricsQuery {
    let (start, end) = window_bounds(window, now);
    let window_secs = u64::try_from((end - start).num_seconds()).unwrap_or(0);
    MetricsQuery {
        metric: metric.to_string(),
        start,
        end,
        step_secs: Some(bucket_secs(panel.bucket.as_deref(), window_secs)),
        label_matchers: filters
            .iter()
            .filter(|f| f.op == FilterOp::Eq)
            .map(|f| LabelMatcher {
                key: f.field.clone(),
                value: f.value.clone(),
            })
            .collect(),
        aggregation: panel
            .measure
            .as_deref()
            .and_then(MetricAggregation::from_key),
    }
}

/// Link into the explorer for a panel's source, carrying the window and filters.
#[must_use]
pub fn explore_href(panel: &Panel, window: Window, filters: &[DashboardFilter]) -> Option<String> {
    let base = match &panel.source {
        PanelSource::Metric { metric } => spectra_metric_explore_path(metric),
        PanelSource::EventTable { table } => spectra_schema_explore_path(table),
        _ => return None,
    };
    let mut parts = match window {
        Window::Relative { secs } => vec![format!("window={secs}")],
        Window::Absolute { from, to } => vec![
            format!("from={}", encode_ops_path_segment(&from.to_rfc3339())),
            format!("to={}", encode_ops_path_segment(&to.to_rfc3339())),
        ],
    };
    parts.extend(
        filters
            .iter()
            .map(|f| format!("f={}", encode_ops_path_segment(&format_filter(f)))),
    );
    Some(format!("{base}?{}", parts.join("&")))
}

#[cfg(test)]
mod tests {
    use chrono::Duration;
    use serde_json::json;

    use super::*;
    use crate::dashboards::view::test_support::*;
    use crate::dashboards::{TableOpts, TableSort};

    #[test]
    fn missing_permissions_skip_text_and_granted_sources() {
        let d = dashboard(vec![
            event("checkout_event", ChartKind::Bar),
            event("checkout_event", ChartKind::Pie),
            panel(
                PanelSource::Metric {
                    metric: "checkout_total".into(),
                },
                ChartKind::TimeSeries,
            ),
            panel(
                PanelSource::Text {
                    markdown: "hi".into(),
                },
                ChartKind::Table,
            ),
        ]);
        let missing = missing_query_permissions(&d, |p| p == "spectra.query.checkout_total");
        assert_eq!(
            missing.into_iter().collect::<Vec<_>>(),
            vec!["spectra.query.checkout_event".to_string()]
        );
        assert!(missing_query_permissions(&d, |_| true).is_empty());
    }

    #[test]
    fn variable_values_come_from_event_tables_with_the_field() {
        let d = dashboard(vec![
            event("orders", ChartKind::Bar),
            event("orders", ChartKind::Table),
            event("customers", ChartKind::Pie),
            event("events", ChartKind::Pie),
            event("unknown", ChartKind::Pie),
            panel(
                PanelSource::Metric {
                    metric: "region_total".into(),
                },
                ChartKind::TimeSeries,
            ),
        ]);
        let fields_of = |t: &str| match t {
            "orders" | "customers" => Some(vec!["region".to_string(), "email".to_string()]),
            "events" => Some(vec!["severity".to_string()]),
            _ => None,
        };
        let pii_of = |t: &str| {
            if t == "customers" {
                BTreeSet::from(["region".to_string()])
            } else {
                BTreeSet::new()
            }
        };
        assert_eq!(
            variable_value_sources(&d, "region", fields_of, pii_of),
            ["orders"]
        );
        assert_eq!(
            variable_value_sources(&d, "host", fields_of, pii_of),
            Vec::<String>::new()
        );
    }

    #[test]
    fn variable_values_request_groups_by_the_field() {
        let req =
            variable_values_request("orders", "region", Window::Relative { secs: 3600 }, now());
        assert_eq!(req.table, "orders");
        assert_eq!(req.view, EventExploreView::BarChart);
        assert_eq!(req.aggregation.group_by_field.as_deref(), Some("region"));
        assert_eq!(req.end, now());
        assert_eq!(req.end - req.start, Duration::hours(1));
    }

    #[test]
    fn merged_variable_values_are_distinct_sorted_and_capped() {
        let merged =
            merge_variable_values(["us-east", "eu-west", "", "us-east", " "].map(String::from));
        assert_eq!(merged, ["eu-west", "us-east"]);
        let many = merge_variable_values((0..150).map(|i| format!("v{i:03}")));
        assert_eq!(many.len(), MAX_VARIABLE_VALUES as usize);
        assert_eq!(many[0], "v000");
    }

    #[test]
    fn effective_filters_skip_fields_the_source_lacks() {
        let p = Panel {
            filters: vec![DashboardFilter {
                field: "severity".into(),
                op: FilterOp::Ne,
                value: "debug".into(),
            }],
            ..event("checkout_event", ChartKind::Bar)
        };
        let d = dashboard(vec![p.clone()]);
        let vars = BTreeMap::from([("host".to_string(), "web-1".to_string())]);
        let fields = vec!["severity".to_string(), "host".to_string()];
        let out = effective_filters(&p, &d.variables, &d.filters, &vars, Some(&fields));
        let names: Vec<&str> = out.iter().map(|f| f.field.as_str()).collect();
        assert_eq!(names, ["host", "severity"]);
        assert_eq!(
            missing_variable_fields(&p, &d.variables, Some(&["severity".to_string()])),
            ["host"]
        );
        let unknown = effective_filters(&p, &d.variables, &d.filters, &vars, None);
        assert_eq!(unknown.len(), 3);
        assert_eq!(
            missing_variable_fields(&p, &d.variables, None),
            Vec::<String>::new()
        );
    }

    #[test]
    fn grid_filter_numbers_only_for_comparisons() {
        let filters = [
            DashboardFilter {
                field: "status".into(),
                op: FilterOp::Eq,
                value: "500".into(),
            },
            DashboardFilter {
                field: "ms".into(),
                op: FilterOp::Gt,
                value: "250".into(),
            },
        ];
        let grid = to_grid_filter(&filters);
        assert_eq!(grid.items[0].value, json!("500"));
        assert_eq!(grid.items[1].value, json!(250));
        assert!(matches!(
            grid.items[1].operator,
            GridFilterOperator::GreaterThan
        ));
    }

    #[test]
    fn measure_and_bucket_parse() {
        assert_eq!(parse_measure(None), (EventMeasure::Count, None));
        assert_eq!(parse_measure(Some("count")), (EventMeasure::Count, None));
        assert_eq!(
            parse_measure(Some("sum(duration_ms)")),
            (EventMeasure::Sum, Some("duration_ms".into()))
        );
        assert_eq!(parse_measure(Some("sum()")), (EventMeasure::Count, None));
        assert_eq!(bucket_secs(Some("5m"), 3_600), 300);
        assert_eq!(bucket_secs(Some("1d"), 3_600), 86_400);
        assert_eq!(bucket_secs(Some("0m"), 3_600), 60);
        assert_eq!(bucket_secs(Some("soon"), 7 * 86_400), 3_600);
        assert_eq!(bucket_secs(None, 6 * 3_600), 300);
    }

    #[test]
    fn captions_name_source_and_measure() {
        let bar = Panel {
            group_by: vec!["status".into()],
            ..event("checkout_event", ChartKind::Bar)
        };
        assert_eq!(panel_caption(&bar), "checkout_event · count by status");
        let series = Panel {
            group_by: vec!["status".into()],
            measure: Some("sum(total)".into()),
            ..event("checkout_event", ChartKind::TimeSeries)
        };
        assert_eq!(panel_caption(&series), "checkout_event · sum(total)");
        assert_eq!(
            panel_caption(&event("checkout_event", ChartKind::Table)),
            "checkout_event · newest rows"
        );
        let text = panel(
            PanelSource::Text {
                markdown: String::new(),
            },
            ChartKind::Table,
        );
        assert_eq!(panel_caption(&text), "Text");
    }

    #[test]
    fn aggregate_request_follows_chart_kind() {
        let bar = Panel {
            group_by: vec!["status".into()],
            ..event("checkout_event", ChartKind::Bar)
        };
        let req = event_aggregate_request(
            &bar,
            "checkout_event",
            Window::Relative { secs: 3_600 },
            now(),
            &[],
        );
        assert_eq!(req.view, EventExploreView::BarChart);
        assert_eq!(req.aggregation.group_by_field.as_deref(), Some("status"));
        assert_eq!(req.end - req.start, Duration::hours(1));
        let series = Panel {
            chart: ChartKind::TimeSeries,
            ..bar
        };
        let req = event_aggregate_request(
            &series,
            "checkout_event",
            Window::Relative { secs: 3_600 },
            now(),
            &[],
        );
        assert_eq!(req.view, EventExploreView::TimeSeries);
        assert_eq!(req.aggregation.group_by_field, None);
    }

    #[test]
    fn rows_query_uses_sort_and_limit() {
        let p = Panel {
            table: Some(TableOpts {
                columns: vec!["id".into()],
                sort: Some(TableSort {
                    column: "value".into(),
                    descending: false,
                }),
                limit: 5,
            }),
            ..event("checkout_event", ChartKind::Table)
        };
        let q = event_rows_query(
            &p,
            "checkout_event",
            Window::Relative { secs: 60 },
            now(),
            &[],
        );
        assert_eq!(q.pagination.page_size, 5);
        assert_eq!(q.sort[0].field, "value");
        assert_eq!(q.sort[0].sort, GridSortDirection::Asc);
        let plain = event_rows_query(
            &event("t", ChartKind::Table),
            "t",
            Window::Relative { secs: 60 },
            now(),
            &[],
        );
        assert_eq!(plain.pagination.page_size, DEFAULT_TABLE_PANEL_ROWS);
        for (limit, want) in [(u32::MAX, MAX_TABLE_PANEL_ROWS), (0, 1)] {
            let crafted = Panel {
                table: Some(TableOpts {
                    columns: Vec::new(),
                    sort: None,
                    limit,
                }),
                ..event("t", ChartKind::Table)
            };
            let q = event_rows_query(&crafted, "t", Window::Relative { secs: 60 }, now(), &[]);
            assert_eq!(q.pagination.page_size, want);
        }
        assert_eq!(plain.sort[0].sort, GridSortDirection::Desc);
    }

    #[test]
    fn metric_query_keeps_only_equality_filters() {
        let p = panel(
            PanelSource::Metric { metric: "m".into() },
            ChartKind::TimeSeries,
        );
        let filters = [
            DashboardFilter {
                field: "host".into(),
                op: FilterOp::Eq,
                value: "a".into(),
            },
            DashboardFilter {
                field: "ms".into(),
                op: FilterOp::Gt,
                value: "1".into(),
            },
        ];
        let q = metrics_query(&p, "m", Window::Relative { secs: 3_600 }, now(), &filters);
        assert_eq!(q.label_matchers.len(), 1);
        assert_eq!(q.step_secs, Some(60));
    }

    #[test]
    fn metrics_query_carries_the_panel_aggregation() {
        let mut p = panel(
            PanelSource::Metric { metric: "m".into() },
            ChartKind::TimeSeries,
        );
        let q = |p: &Panel| metrics_query(p, "m", Window::Relative { secs: 3_600 }, now(), &[]);
        assert_eq!(q(&p).aggregation, None);
        p.measure = Some("max".into());
        assert_eq!(q(&p).aggregation, Some(MetricAggregation::Max));
        p.measure = Some("count".into());
        assert_eq!(q(&p).aggregation, None);
    }

    #[test]
    fn explore_href_carries_window_and_filters() {
        let p = event("checkout_event", ChartKind::Bar);
        let f = [DashboardFilter {
            field: "status".into(),
            op: FilterOp::Eq,
            value: "500".into(),
        }];
        assert_eq!(
            explore_href(&p, Window::Relative { secs: 3_600 }, &f).as_deref(),
            Some("/spectra/schema/checkout_event/explore?window=3600&f=status%3Aeq%3A500")
        );
        let text = panel(
            PanelSource::Text {
                markdown: String::new(),
            },
            ChartKind::Table,
        );
        assert_eq!(explore_href(&text, Window::Relative { secs: 1 }, &[]), None);
    }
}

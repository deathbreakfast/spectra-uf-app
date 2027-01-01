//! Map a query link onto the event explorer's view and aggregation settings and back.

use spectra_backend::{QueryBucket, QueryLink, QueryMeasure, QueryView};
use spectra_core::{EventAggregationSpec, EventExploreView, EventMeasure};

use crate::components::query::normalize_view;

/// Default time bucket when a link has none: one hour.
pub const DEFAULT_BUCKET_SECS: u64 = 3_600;

/// Explorer view for a link view. No view, and `stat` (which the event explorer doesn't
/// draw), open on the Event log.
#[must_use]
pub const fn explore_view(view: Option<QueryView>) -> EventExploreView {
    match view {
        Some(QueryView::Series) => EventExploreView::TimeSeries,
        Some(QueryView::Bar) => EventExploreView::BarChart,
        Some(QueryView::Pie) => EventExploreView::PieChart,
        Some(QueryView::Table) => EventExploreView::Table,
        Some(QueryView::Log | QueryView::Stat) | None => EventExploreView::EventLog,
    }
}

/// Link view for an explorer view.
#[must_use]
pub const fn link_view(view: EventExploreView) -> QueryView {
    match normalize_view(view) {
        EventExploreView::TimeSeries | EventExploreView::LineChart => QueryView::Series,
        EventExploreView::BarChart => QueryView::Bar,
        EventExploreView::PieChart => QueryView::Pie,
        EventExploreView::Table => QueryView::Table,
        EventExploreView::EventLog => QueryView::Log,
    }
}

fn link_measure(link: &QueryLink) -> (EventMeasure, Option<String>) {
    match &link.measure {
        Some(QueryMeasure::Sum(field)) => (EventMeasure::Sum, Some(field.clone())),
        Some(QueryMeasure::Count) | None => (EventMeasure::Count, None),
    }
}

/// Aggregation request for a link: grouping only where `view` uses it.
#[must_use]
pub fn aggregation_for(link: &QueryLink, view: EventExploreView) -> EventAggregationSpec {
    let (measure, measure_field) = link_measure(link);
    let view = normalize_view(view);
    let slices = matches!(
        view,
        EventExploreView::BarChart | EventExploreView::PieChart
    );
    let table = view == EventExploreView::Table;
    EventAggregationSpec {
        measure,
        measure_field,
        time_bucket_secs: Some(link.bucket.map_or(DEFAULT_BUCKET_SECS, QueryBucket::secs)),
        group_by_field: link.group.clone().filter(|_| slices),
        row_fields: link.group.iter().filter(|_| table).cloned().collect(),
        pivot_field: link.split.clone().filter(|_| table),
    }
}

/// Bucket widths the Bucket Select offers, in seconds.
pub const BUCKETS: [(u64, &str); 5] = [
    (60, "1 minute"),
    (300, "5 minutes"),
    (900, "15 minutes"),
    (3_600, "1 hour"),
    (86_400, "1 day"),
];

/// Label for a bucket width: a named width, or "150 seconds" for one a link brought in.
#[must_use]
pub fn bucket_label(secs: u64) -> String {
    BUCKETS
        .iter()
        .find(|(s, _)| *s == secs)
        .map_or_else(|| format!("{secs} seconds"), |(_, l)| (*l).to_string())
}

/// Measure Select value for a link measure: `count` or `sum:<field>`.
#[must_use]
pub fn measure_key(measure: Option<&QueryMeasure>) -> String {
    match measure {
        Some(QueryMeasure::Sum(field)) => format!("sum:{field}"),
        Some(QueryMeasure::Count) | None => "count".to_string(),
    }
}

/// Writes a Measure Select value into `link`; a link left on Count stays without one.
pub fn apply_measure(link: &mut QueryLink, key: &str) {
    let measure = key
        .strip_prefix("sum:")
        .filter(|f| !f.is_empty())
        .map_or(QueryMeasure::Count, |f| QueryMeasure::Sum(f.to_string()));
    if link.measure.clone().unwrap_or(QueryMeasure::Count) != measure {
        link.measure = Some(measure);
    }
}

/// Writes a bucket width into `link`; the default width leaves a bare link bare.
pub fn apply_bucket(link: &mut QueryLink, secs: u64) {
    if link.bucket.map_or(DEFAULT_BUCKET_SECS, QueryBucket::secs) != secs {
        link.bucket = QueryBucket::from_secs(secs);
    }
}

/// A field Select's value as a link field: empty means none.
#[must_use]
pub fn picked_field(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_round_trip_happy_path() {
        for view in [
            EventExploreView::EventLog,
            EventExploreView::TimeSeries,
            EventExploreView::BarChart,
            EventExploreView::PieChart,
            EventExploreView::Table,
        ] {
            assert_eq!(explore_view(Some(link_view(view))), view);
        }
        assert_eq!(explore_view(None), EventExploreView::EventLog);
    }

    #[test]
    fn stat_view_opens_event_log_sad_path() {
        assert_eq!(
            explore_view(Some(QueryView::Stat)),
            EventExploreView::EventLog
        );
    }

    #[test]
    fn aggregation_groups_only_where_view_uses_it_happy_path() {
        let mut link = QueryLink::event("t");
        link.group = Some("status".into());
        link.split = Some("region".into());
        link.measure = Some(QueryMeasure::Sum("value".into()));
        link.bucket = QueryBucket::from_secs(150);

        let bar = aggregation_for(&link, EventExploreView::BarChart);
        assert_eq!(bar.group_by_field.as_deref(), Some("status"));
        assert!(bar.row_fields.is_empty() && bar.pivot_field.is_none());
        assert_eq!(bar.measure, EventMeasure::Sum);
        assert_eq!(bar.measure_field.as_deref(), Some("value"));
        assert_eq!(bar.time_bucket_secs, Some(150));

        let table = aggregation_for(&link, EventExploreView::Table);
        assert_eq!(table.row_fields, vec!["status".to_string()]);
        assert_eq!(table.pivot_field.as_deref(), Some("region"));
        assert!(table.group_by_field.is_none());

        let series = aggregation_for(&link, EventExploreView::TimeSeries);
        assert!(series.group_by_field.is_none() && series.row_fields.is_empty());
    }

    #[test]
    fn measure_keys_round_trip_and_count_stays_bare_happy_path() {
        let bare = QueryLink::event("t");
        let mut link = bare.clone();
        apply_measure(&mut link, &measure_key(None));
        assert_eq!(link, bare, "a bare link stays bare");
        apply_measure(&mut link, "sum:amount_cents");
        assert_eq!(link.measure, Some(QueryMeasure::Sum("amount_cents".into())));
        assert_eq!(measure_key(link.measure.as_ref()), "sum:amount_cents");
        apply_measure(&mut link, "count");
        assert_eq!(link.measure, Some(QueryMeasure::Count));
    }

    #[test]
    fn sum_without_a_field_counts_sad_path() {
        let mut link = QueryLink::event("t");
        apply_measure(&mut link, "sum:");
        assert_eq!(link.measure, None);
    }

    #[test]
    fn buckets_write_only_when_changed_happy_path() {
        let mut link = QueryLink::event("t");
        apply_bucket(&mut link, DEFAULT_BUCKET_SECS);
        assert_eq!(link.bucket, None);
        apply_bucket(&mut link, 300);
        assert_eq!(link.bucket, QueryBucket::from_secs(300));
        assert_eq!(bucket_label(300), "5 minutes");
        assert_eq!(bucket_label(150), "150 seconds");
    }

    #[test]
    fn blank_field_pick_is_none_sad_path() {
        assert_eq!(picked_field("  "), None);
        assert_eq!(picked_field("status").as_deref(), Some("status"));
    }
}

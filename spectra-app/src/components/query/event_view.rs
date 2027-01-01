use spectra_core::EventExploreView;

/// Line chart is an alias of Time series, which the explorer draws in its place.
#[must_use]
pub const fn normalize_view(view: EventExploreView) -> EventExploreView {
    match view {
        EventExploreView::LineChart => EventExploreView::TimeSeries,
        other => other,
    }
}

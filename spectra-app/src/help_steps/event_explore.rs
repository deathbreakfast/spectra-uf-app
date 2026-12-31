//! Spotlight steps for event explore (`/spectra/schema/:name/explore`).

use leptos::prelude::*;
use uf_help_macros::help_spotlight_step;

use super::help_stack;

/// Centered intro for the event explorer.
#[help_spotlight_step(
    route = "/spectra/schema/:name/explore",
    feature_highlight = "spectra-event-intro",
    title = "Explore an event table",
    order = 10
)]
#[component]
pub fn SpectraEventIntroHelp() -> impl IntoView {
    help_stack(
        "help-step-spectra-event-intro",
        "Every change applies at once. The address keeps the whole view, so Copy link sends exactly what you see.",
        None,
        &[],
    )
}

/// The shared window picker.
#[help_spotlight_step(
    route = "/spectra/schema/:name/explore",
    feature_highlight = "spectra-event-window",
    title = "Pick a window",
    spotlight = "spectra-time-window",
    position = "bottom",
    order = 20
)]
#[component]
pub fn SpectraEventWindowHelp() -> impl IntoView {
    help_stack(
        "help-step-spectra-event-window",
        "Presets end now. Custom range fixes a start and an end, and the link keeps them.",
        None,
        &[],
    )
}

/// View tabs.
#[help_spotlight_step(
    route = "/spectra/schema/:name/explore",
    feature_highlight = "spectra-event-view-tabs",
    title = "Rows or a chart",
    spotlight = "spectra-event-view-tabs",
    position = "bottom",
    order = 30
)]
#[component]
pub fn SpectraEventViewTabsHelp() -> impl IntoView {
    help_stack(
        "help-step-spectra-event-view-tabs",
        "Charts add Measure, and Bucket or Group by, beside the window.",
        Some("Group by lists only this table's fields."),
        &[],
    )
}

/// Typed filters.
#[help_spotlight_step(
    route = "/spectra/schema/:name/explore",
    feature_highlight = "spectra-event-filters",
    title = "Filters",
    spotlight = "spectra-event-filters",
    position = "bottom",
    order = 40
)]
#[component]
pub fn SpectraEventFiltersHelp() -> impl IntoView {
    help_stack(
        "help-step-spectra-event-filters",
        "Filters keep their type: numbers compare, text matches. Personal fields filter only on whether they're set.",
        None,
        &[],
    )
}

/// Results viewport.
#[help_spotlight_step(
    route = "/spectra/schema/:name/explore",
    feature_highlight = "spectra-event-viewport",
    title = "Masked values",
    spotlight = "spectra-event-explore-viewport",
    position = "top",
    order = 50
)]
#[component]
pub fn SpectraEventViewportHelp() -> impl IntoView {
    help_stack(
        "help-step-spectra-event-viewport",
        "*** marks a personal field, not missing data.",
        Some("Charts grouped by one use stand-ins that reset with each query."),
        &[],
    )
}

/// Left navigation on event explore.
#[help_spotlight_step(
    route = "/spectra/schema/:name/explore",
    feature_highlight = "spectra-event-nav",
    title = "Finding your way",
    spotlight = "spectra-nav",
    position = "right",
    order = 60
)]
#[component]
pub fn SpectraEventNavHelp() -> impl IntoView {
    help_stack(
        "help-step-spectra-event-nav",
        "Use the left menu to leave explore and open Home or Schemas.",
        Some("Replay anytime: Help → Replay this route."),
        &[],
    )
}

use chrono::{DateTime, Utc};
use leptos::prelude::*;
use orbital::components::{Caption1, Title3};
use orbital::primitives::{Button, ButtonAppearance, Flex, FlexAlign, FlexGap};
use spectra_backend::QueryWindow;

use crate::components::query::{CopyQueryLink, QueryToolbarMaterial, TimeWindowPicker};
use crate::explore_time::ExploreLinkState;

#[component]
pub fn MetricToolbar(
    /// URL state the window writes to.
    link: ExploreLinkState,
    /// Window the picker starts from.
    window: QueryWindow,
    /// Callback invoked when the operator requests a refresh.
    on_refresh: Callback<()>,
    /// Last successful refresh time (UTC), when known.
    #[prop(into)]
    last_refreshed: Signal<Option<DateTime<Utc>>>,
) -> impl IntoView {
    view! {
        <QueryToolbarMaterial>
            <Flex align=FlexAlign::End>
                <div id="spectra-metric-time-range">
                    <TimeWindowPicker link=link seed=window />
                </div>
                <span data-testid="spectra-refresh-data">
                    <Button appearance=ButtonAppearance::Secondary on:click=move |_| on_refresh.run(())>
                        "Refresh Data"
                    </Button>
                </span>
                <Caption1>
                    {move || {
                        last_refreshed
                            .get()
                            .map_or_else(String::new, |ts| {
                                format!("Last refreshed {}", ts.format("%H:%M:%S UTC"))
                            })
                    }}
                </Caption1>
            </Flex>
        </QueryToolbarMaterial>
    }
}

/// Title row for metric explore, with the Copy link icon (Refresh stays on the toolbar).
#[component]
pub fn MetricExploreTitle(
    /// Metric name for the heading.
    #[prop(into)]
    metric_name: Signal<String>,
) -> impl IntoView {
    view! {
        <Flex align=FlexAlign::Center gap=FlexGap::Small>
            <Title3>{move || metric_name.get()}</Title3>
            <CopyQueryLink />
        </Flex>
    }
}

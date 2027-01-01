use leptos::prelude::*;
use orbital::components::{Caption1, SpacingSize};
use orbital::primitives::{
    Badge, BadgeAppearance, BadgeColor, BadgeSize, Flex, FlexAlign, FlexGap, FlexWrap,
};
use orbital_datatable::PageFetcher;
use spectra_core::{EventAggregateResult, EventExploreView, EventQueryResult};

use crate::components::explore::{EventAggregateTablePanel, EventPiePanel, EventSeriesPanel};
use crate::components::query::normalize_view;
use crate::components::tables::SpectraEventDataGrid;

/// "a", "a and b", "a, b and c".
fn join_names(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Why some columns read `***`, or `None` when no shown column is personal.
#[must_use]
pub fn masked_hint(masked: &[String]) -> Option<String> {
    let (verb, show) = if masked.len() == 1 {
        ("is", "shows")
    } else {
        ("are", "show")
    };
    (!masked.is_empty())
        .then(|| format!("{} {verb} personal and {show} as ***.", join_names(masked)))
}

/// Why a chart's groups read "Customer 1", "Customer 2", or `None` when no grouped field
/// is personal.
#[must_use]
pub fn stand_in_hint(fields: &[String]) -> Option<String> {
    let verb = if fields.len() == 1 { "is" } else { "are" };
    (!fields.is_empty()).then(|| {
        format!(
            "{} {verb} personal, so its groups show as stand-ins that hold for this query only.",
            join_names(fields)
        )
    })
}

/// Masked badge and a line saying why.
fn hint_row(text: String) -> impl IntoView {
    view! {
        <div data-testid="spectra-event-masked-hint">
            <Flex gap=SpacingSize::Size80.flex_gap() align=FlexAlign::Center wrap=FlexWrap::Wrap>
                <Badge appearance=BadgeAppearance::Tint color=BadgeColor::Warning size=BadgeSize::Small>
                    "Masked"
                </Badge>
                <Caption1>{text}</Caption1>
            </Flex>
        </div>
    }
}

fn chart_body(chart: AnyView) -> impl IntoView {
    view! {
        <div
            data-testid="spectra-event-explore-chart-body"
            style="flex: 1 1 auto; min-height: 0; display: flex; flex-direction: column;"
        >
            {chart}
        </div>
    }
}

/// Results for the applied view: the rows grid for Rows, the chart alone for every other
/// view, and a Masked hint when personal fields show as `***` or as stand-ins.
#[component]
pub fn EventExploreViewport(
    /// Applied view.
    view: EventExploreView,
    /// Event log rows when the applied view is Rows.
    row_result: Option<EventQueryResult>,
    /// Aggregate payload for chart views.
    aggregate_result: Option<EventAggregateResult>,
    /// Group-by field for bar/pie EmptyState when unset.
    group_by_field: Option<String>,
    /// Row-key fields for Table's EmptyState when unset.
    row_fields: Vec<String>,
    /// Column field/header pairs when the rows have none yet.
    column_fields: Vec<(String, String)>,
    /// The table's personal fields.
    #[prop(default = Vec::new())]
    personal: Vec<String>,
    /// Personal fields this chart groups by; their groups arrive as stand-ins.
    #[prop(default = Vec::new())]
    stand_in_fields: Vec<String>,
    /// Server page fetcher for the Rows view.
    #[prop(default = None)]
    event_log_fetcher: Option<PageFetcher>,
) -> impl IntoView {
    let view = normalize_view(view);

    let body = match view {
        EventExploreView::EventLog => {
            let shown: Vec<String> = row_result.as_ref().map_or_else(
                || column_fields.iter().map(|(f, _)| f.clone()).collect(),
                |r| r.columns.iter().map(|c| c.field.clone()).collect(),
            );
            let masked: Vec<String> = personal
                .iter()
                .filter(|p| shown.contains(p))
                .cloned()
                .collect();
            view! {
                <SpectraEventDataGrid
                    result=row_result
                    column_fields=column_fields
                    personal=personal
                    fetcher=event_log_fetcher
                />
                {masked_hint(&masked).map(hint_row)}
            }
            .into_any()
        }
        EventExploreView::TimeSeries | EventExploreView::LineChart => aggregate_result.map_or_else(
            || ().into_any(),
            |r| chart_body(view! { <EventSeriesPanel result=r /> }.into_any()).into_any(),
        ),
        EventExploreView::PieChart | EventExploreView::BarChart => aggregate_result.map_or_else(
            || ().into_any(),
            |r| {
                view! {
                    {chart_body(view! {
                        <EventPiePanel view=view result=r group_by_field=group_by_field />
                    }.into_any())}
                    {stand_in_hint(&stand_in_fields).map(hint_row)}
                }
                .into_any()
            },
        ),
        EventExploreView::Table => {
            let row_fields_selected = !row_fields.is_empty();
            aggregate_result.map_or_else(
                || ().into_any(),
                |r| {
                    view! {
                        {chart_body(view! {
                            <EventAggregateTablePanel result=r row_fields_selected=row_fields_selected />
                        }.into_any())}
                        {stand_in_hint(&stand_in_fields).map(hint_row)}
                    }
                    .into_any()
                },
            )
        }
    };

    view! {
        <div id="spectra-event-explore-viewport" data-testid="spectra-event-explore-viewport" style="height: 100%;">
            <Flex vertical=true gap=FlexGap::Small fill=true>
                {body}
            </Flex>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(n: &[&str]) -> Vec<String> {
        n.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn masked_hint_names_each_personal_column_happy_path() {
        assert_eq!(
            masked_hint(&names(&["customer_email"])).as_deref(),
            Some("customer_email is personal and shows as ***.")
        );
        assert_eq!(
            masked_hint(&names(&["a", "b", "c"])).as_deref(),
            Some("a, b and c are personal and show as ***.")
        );
    }

    #[test]
    fn no_personal_columns_means_no_hint_sad_path() {
        assert_eq!(masked_hint(&[]), None);
        assert_eq!(stand_in_hint(&[]), None);
    }

    #[test]
    fn stand_in_hint_says_they_reset_happy_path() {
        let text = stand_in_hint(&names(&["customer_email"])).unwrap_or_default();
        assert!(text.starts_with("customer_email is personal"), "{text}");
        assert!(text.contains("this query only"));
    }
}

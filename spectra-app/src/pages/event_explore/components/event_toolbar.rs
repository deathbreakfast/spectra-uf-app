//! The event explorer's toolbar: window, the controls the view uses, view tabs and filters.
//! Every change rewrites the URL at once; the results read the URL, never these controls.

use leptos::prelude::*;
use orbital::components::{Caption1Strong, SpacingSize, Tab, TabList, Tag, TagGroup};
use orbital::primitives::{
    Button, ButtonAppearance, Card, CardContent, Field, Flex, FlexAlign, FlexWrap, Select,
    SelectBind,
};
use spectra_backend::{ExploreField, FieldKind, LinkFilter, QueryBucket, QueryLink, QueryView};
use spectra_core::EventExploreView;

use super::link_query::{
    apply_bucket, apply_measure, bucket_label, explore_view, link_view, measure_key, picked_field,
    BUCKETS, DEFAULT_BUCKET_SECS,
};
use crate::components::query::{filter_label, AddFilter, TimeWindowPicker};
use crate::explore_time::ExploreLinkState;

/// The view tabs, in order: Rows, then the chart views.
const VIEW_TABS: [(QueryView, &str); 5] = [
    (QueryView::Log, "Rows"),
    (QueryView::Series, "Time series"),
    (QueryView::Bar, "Bar"),
    (QueryView::Pie, "Pie"),
    (QueryView::Table, "Table"),
];

/// `(value, label)` options for a field Select over the schema's own fields. A personal
/// field says its groups show as stand-ins. A value a link brought in that the schema
/// doesn't have stays listed, so the Select still shows it.
fn field_options(fields: &[ExploreField], current: &str) -> Vec<(String, String)> {
    let mut options: Vec<(String, String)> = fields
        .iter()
        .map(|f| {
            let label = if f.personal {
                format!("{} (shown as stand-ins)", f.name)
            } else {
                f.name.clone()
            };
            (f.name.clone(), label)
        })
        .collect();
    if !current.is_empty() && !options.iter().any(|(v, _)| v == current) {
        options.push((current.to_string(), current.to_string()));
    }
    options
}

/// Measure options: Count, then Sum of each numeric field.
fn measure_options(fields: &[ExploreField], current: &str) -> Vec<(String, String)> {
    let mut options = vec![("count".to_string(), "Count".to_string())];
    options.extend(
        fields
            .iter()
            .filter(|f| f.kind == FieldKind::Number && !f.personal)
            .map(|f| (format!("sum:{}", f.name), format!("Sum of {}", f.name))),
    );
    if !options.iter().any(|(v, _)| v == current) {
        let field = current.strip_prefix("sum:").unwrap_or(current);
        options.push((current.to_string(), format!("Sum of {field}")));
    }
    options
}

fn option_views(options: Vec<(String, String)>) -> impl IntoView {
    options
        .into_iter()
        .map(|(value, label)| view! { <option value=value>{label}</option> })
        .collect_view()
}

/// A field Select whose options follow the schema's fields.
fn field_select(
    value: RwSignal<String>,
    fields: Signal<Vec<ExploreField>>,
    empty_label: &'static str,
) -> impl IntoView {
    move || {
        let options = fields.with(|f| field_options(f, &value.get_untracked()));
        view! {
            <Select bind=SelectBind::new(value)>
                <option value="">{empty_label}</option>
                {option_views(options)}
            </Select>
        }
    }
}

/// Explore controls across the top of the event explorer.
#[component]
pub fn EventToolbar(
    /// URL state the controls write to.
    link: ExploreLinkState,
    /// Query the controls start from.
    seed: QueryLink,
    /// The view the URL asks for, which decides the controls shown.
    #[prop(into)]
    view: Signal<EventExploreView>,
    /// The filters in the URL.
    #[prop(into)]
    filters: Signal<Vec<LinkFilter>>,
    /// The table's fields.
    #[prop(into)]
    fields: Signal<Vec<ExploreField>>,
) -> impl IntoView {
    let measure = RwSignal::new(measure_key(seed.measure.as_ref()));
    Effect::new(move |_| {
        let key = measure.get();
        link.update(|l| apply_measure(l, &key));
    });

    let seed_bucket = seed.bucket.map_or(DEFAULT_BUCKET_SECS, QueryBucket::secs);
    let bucket = RwSignal::new(seed_bucket.to_string());
    Effect::new(move |_| {
        if let Ok(secs) = bucket.get().parse::<u64>() {
            link.update(|l| apply_bucket(l, secs));
        }
    });

    // Bar and Pie group by this field; the Table view uses it for its rows.
    let group = RwSignal::new(seed.group.clone().unwrap_or_default());
    Effect::new(move |_| {
        let field = picked_field(&group.get());
        link.update(|l| l.group = field);
    });
    let split = RwSignal::new(seed.split.clone().unwrap_or_default());
    Effect::new(move |_| {
        let field = picked_field(&split.get());
        link.update(|l| l.split = field);
    });

    let measure_select = move || {
        let options = fields.with(|f| measure_options(f, &measure.get_untracked()));
        view! { <Select bind=SelectBind::new(measure)>{option_views(options)}</Select> }
    };
    let mut buckets: Vec<u64> = BUCKETS.iter().map(|(s, _)| *s).collect();
    if !buckets.contains(&seed_bucket) {
        buckets.push(seed_bucket);
    }
    let buckets = StoredValue::new(buckets);

    let is = move |views: &'static [EventExploreView]| move || views.contains(&view.get());

    view! {
        <div id="spectra-event-toolbar" data-testid="spectra-event-toolbar">
            <Card>
                <CardContent>
                    <Flex vertical=true gap=SpacingSize::Size120.flex_gap()>
                        <Flex gap=SpacingSize::Size120.flex_gap() align=FlexAlign::End wrap=FlexWrap::Wrap>
                            <TimeWindowPicker link=link seed=seed.window />
                            <Show when=move || view.get() != EventExploreView::EventLog>
                                <Field label="Measure">
                                    <div data-testid="spectra-event-measure">{measure_select}</div>
                                </Field>
                            </Show>
                            <Show when=is(&[EventExploreView::TimeSeries, EventExploreView::LineChart])>
                                <Field label="Bucket">
                                    <div data-testid="spectra-event-bucket">
                                        <Select bind=SelectBind::new(bucket)>
                                            {buckets.get_value().into_iter().map(|secs| view! {
                                                <option value=secs.to_string()>{bucket_label(secs)}</option>
                                            }).collect_view()}
                                        </Select>
                                    </div>
                                </Field>
                            </Show>
                            <Show when=is(&[EventExploreView::BarChart, EventExploreView::PieChart])>
                                <Field label="Group by">
                                    <div data-testid="spectra-event-group-by">
                                        {field_select(group, fields, "Pick a field")}
                                    </div>
                                </Field>
                            </Show>
                            <Show when=is(&[EventExploreView::Table])>
                                <Field label="Rows">
                                    <div data-testid="spectra-event-rows">
                                        {field_select(group, fields, "Pick a field")}
                                    </div>
                                </Field>
                                <Field label="Columns">
                                    <div data-testid="spectra-event-columns">
                                        {field_select(split, fields, "None")}
                                    </div>
                                </Field>
                            </Show>
                        </Flex>
                        <EventViewTabs link=link seed=explore_view(seed.view) />
                        <FilterBar link=link filters=filters fields=fields />
                    </Flex>
                </CardContent>
            </Card>
        </div>
    }
}

/// Rows, Time series, Bar, Pie and Table. Picking one applies it at once.
#[component]
fn EventViewTabs(link: ExploreLinkState, seed: EventExploreView) -> impl IntoView {
    let selected = RwSignal::new(link_view(seed).token().to_string());
    Effect::new(move |_| {
        let token = selected.get();
        let Some(picked) = QueryView::ALL.into_iter().find(|v| v.token() == token) else {
            return;
        };
        let target = explore_view(Some(picked));
        link.update(|l| {
            // A link with no view already opens on Rows; leave it without one.
            if explore_view(l.view) != target {
                l.view = Some(picked);
            }
        });
    });
    view! {
        <div id="spectra-event-view-tabs" data-testid="spectra-event-view-tabs">
            <TabList selected_value=selected>
                {VIEW_TABS.iter().map(|(v, label)| view! {
                    <Tab value=v.token()>{*label}</Tab>
                }).collect_view()}
            </TabList>
        </div>
    }
}

/// The filters as Tags, each removable, with Add filter.
#[component]
fn FilterBar(
    link: ExploreLinkState,
    filters: Signal<Vec<LinkFilter>>,
    fields: Signal<Vec<ExploreField>>,
) -> impl IntoView {
    let adding = RwSignal::new(false);
    let remove = move |index: String| {
        if let Ok(i) = index.parse::<usize>() {
            link.update(|l| {
                if i < l.filters.len() {
                    l.filters.remove(i);
                }
            });
        }
    };
    let on_add = Callback::new(move |filter: LinkFilter| {
        link.update(|l| l.filters.push(filter));
        adding.set(false);
    });
    view! {
        <div id="spectra-event-filters" data-testid="spectra-event-filters">
            <Flex vertical=true gap=SpacingSize::Size80.flex_gap()>
                <Flex gap=SpacingSize::Size80.flex_gap() align=FlexAlign::Center wrap=FlexWrap::Wrap>
                    <Caption1Strong>"Filters"</Caption1Strong>
                    <TagGroup dismissible=true on_dismiss=remove>
                        {move || filters.get().into_iter().enumerate().map(|(i, f)| {
                            let label = filter_label(&f);
                            view! {
                                <Tag value=i.to_string() dismiss_label=format!("Remove filter {label}")>
                                    {label.clone()}
                                </Tag>
                            }
                        }).collect_view()}
                    </TagGroup>
                    <span data-testid="spectra-event-add-filter">
                        <Button
                            appearance=ButtonAppearance::Subtle
                            icon=icondata::AiPlusOutlined
                            on_click=Callback::new(move |_| adding.update(|a| *a = !*a))
                        >
                            "Add filter"
                        </Button>
                    </span>
                </Flex>
                <Show when=move || adding.get()>
                    <AddFilter fields=fields on_add=on_add />
                </Show>
            </Flex>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(name: &str, kind: FieldKind, personal: bool) -> ExploreField {
        ExploreField {
            name: name.into(),
            kind,
            personal,
        }
    }

    fn orders() -> Vec<ExploreField> {
        vec![
            field("status", FieldKind::Text, false),
            field("amount_cents", FieldKind::Number, false),
            field("customer_email", FieldKind::Text, true),
        ]
    }

    #[test]
    fn group_by_lists_only_schema_fields_happy_path() {
        let options = field_options(&orders(), "");
        let values: Vec<&str> = options.iter().map(|(v, _)| v.as_str()).collect();
        assert_eq!(values, ["status", "amount_cents", "customer_email"]);
        assert_eq!(options[2].1, "customer_email (shown as stand-ins)");
        for invented in ["severity", "value", "id"] {
            assert!(
                !values.contains(&invented),
                "{invented} isn't in the schema"
            );
        }
    }

    #[test]
    fn link_field_outside_the_schema_stays_visible_sad_path() {
        let options = field_options(&orders(), "severity");
        assert_eq!(options.last().map(|(v, _)| v.as_str()), Some("severity"));
    }

    #[test]
    fn sum_offers_only_numeric_fields_happy_path() {
        let options = measure_options(&orders(), "count");
        let values: Vec<&str> = options.iter().map(|(v, _)| v.as_str()).collect();
        assert_eq!(values, ["count", "sum:amount_cents"]);
        assert_eq!(options[1].1, "Sum of amount_cents");
    }

    #[test]
    fn view_tabs_cover_every_explorer_view_happy_path() {
        let views: Vec<EventExploreView> = VIEW_TABS
            .iter()
            .map(|(v, _)| explore_view(Some(*v)))
            .collect();
        assert_eq!(
            views,
            [
                EventExploreView::EventLog,
                EventExploreView::TimeSeries,
                EventExploreView::BarChart,
                EventExploreView::PieChart,
                EventExploreView::Table,
            ]
        );
    }
}

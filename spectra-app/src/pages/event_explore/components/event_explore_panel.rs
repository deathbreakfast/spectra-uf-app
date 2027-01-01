use chrono::{DateTime, Utc};
use leptos::prelude::*;
use orbital::components::SpacingSize;
use orbital::primitives::{Flex, MessageBar, MessageBarIntent};
use serde::{Deserialize, Serialize};
use spectra_backend::query_url::resolve;
use spectra_backend::{ExploreField, QueryLink, QueryView};
use spectra_core::{
    EventAggregateRequest, EventAggregateResult, EventAggregationSpec, EventExploreView,
    EventQueryResult,
};

use crate::components::explore::{EventExploreSkeleton, EventExploreViewport};
use crate::components::query::PermissionDeniedState;
use crate::components::tables::{build_event_log_fetcher, link_filters_to_grid, EventLogScope};
use crate::explore_time::ExploreLinkState;
use crate::server::{
    get_explore_fields, get_schema_metadata, query_event_aggregate, query_events,
    server_fn_is_permission_denied,
};

use super::event_toolbar::EventToolbar;
use super::link_query::{aggregation_for, explore_view};

#[derive(Clone, Serialize, Deserialize)]
enum ExploreData {
    /// First Rows page; the grid fetches later pages for the same scope.
    Rows {
        table: String,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        first_page: EventQueryResult,
    },
    Aggregate(EventAggregateResult),
}

/// Personal fields the aggregation groups by; the server sends their groups as stand-ins.
fn stand_in_fields(spec: &EventAggregationSpec, personal: &[String]) -> Vec<String> {
    let mut grouped: Vec<&String> = spec.group_by_field.iter().collect();
    grouped.extend(spec.row_fields.iter());
    grouped.extend(spec.pivot_field.iter());
    let mut out: Vec<String> = Vec::new();
    for field in grouped {
        if personal.contains(field) && !out.contains(field) {
            out.push(field.clone());
        }
    }
    out
}

#[component]
pub fn EventExplorePanel(
    /// Reactive signal for the table identifier.
    table: Memo<String>,
    /// The explore query in the URL, which every control writes to.
    link: ExploreLinkState,
) -> impl IntoView {
    let query = Memo::new(move |_| {
        link.current
            .with(|c| c.as_ref().map(|c| c.link.clone()))
            .unwrap_or_else(|| QueryLink::event(table.get()))
    });
    let applied_view = Memo::new(move |_| query.with(|q| explore_view(q.view)));
    let filters = Memo::new(move |_| query.with(|q| q.filters.clone()));

    let schema_res = Resource::new(
        move || table.get(),
        |name| async move { get_schema_metadata(name).await },
    );
    // Keyed on the table alone, so view and filter changes never refetch it.
    let fields_res = Resource::new(
        move || table.get(),
        |name| async move { get_explore_fields(name).await },
    );
    let fields = Memo::new(move |_| fields_res.get().and_then(Result::ok).unwrap_or_default());

    let column_fields = Memo::new(move |_| {
        let mut cols = vec![("ts".to_string(), "ts".to_string())];
        if let Some(Ok(Some(d))) = schema_res.get() {
            cols.extend(d.fields.into_iter().map(|f| (f.name.clone(), f.name)));
        }
        cols
    });

    let explore_res = Resource::new(
        move || {
            let q = query.get();
            let view = explore_view(q.view);
            let agg_key = serde_json::to_string(&aggregation_for(&q, view)).unwrap_or_default();
            (table.get(), q.window, view, agg_key, q.filters)
        },
        |(table, window, view, agg_key, filters)| async move {
            let agg: EventAggregationSpec = serde_json::from_str(&agg_key)
                .unwrap_or_else(|_| aggregation_for(&QueryLink::event(table.clone()), view));
            let (start, end) = window.bounds(Utc::now());
            match view {
                EventExploreView::EventLog => {
                    let scope = EventLogScope {
                        table: table.clone(),
                        start,
                        end,
                        filters,
                    };
                    let first_page = query_events(scope.first_page_query()).await?;
                    Ok::<ExploreData, ServerFnError>(ExploreData::Rows {
                        table,
                        start,
                        end,
                        first_page,
                    })
                }
                other => {
                    let result = query_event_aggregate(EventAggregateRequest {
                        table: table.clone(),
                        start,
                        end,
                        partition: None,
                        filter: link_filters_to_grid(&filters),
                        view: other,
                        aggregation: agg,
                    })
                    .await?;
                    Ok::<ExploreData, ServerFnError>(ExploreData::Aggregate(result))
                }
            }
        },
    );

    // The query as opened (or as last changed from outside). Fields picked in the controls
    // come from the field lists, so only fields that arrived with a link are checked.
    let opened = Memo::new(move |_| {
        link.seed_rev.track();
        query.get_untracked()
    });

    // What the link asks for that this explorer can't show as asked.
    let notices = move || {
        let mut out: Vec<String> = Vec::new();
        if let Some(err) = link
            .current
            .with(|c| c.as_ref().and_then(|c| c.error.clone()))
        {
            out.push(format!(
                "{err}, so this opens {} with its default settings.",
                table.get()
            ));
        }
        let q = query.get();
        if q.view == Some(QueryView::Stat) {
            out.push("The event explorer has no Stat view, so this link opens on Rows.".into());
        }
        if let Some(Ok(Some(schema))) = schema_res.get() {
            let still_used = q.referenced_fields();
            let unknown: Vec<String> = opened
                .with(|o| resolve(o, &schema))
                .into_iter()
                .filter(|f| still_used.contains(f))
                .collect();
            if !unknown.is_empty() {
                out.push(format!(
                    "This link uses fields {} doesn't have: {}.",
                    schema.table_or_metric,
                    unknown.join(", ")
                ));
            }
        }
        out.into_iter()
            .map(|text| {
                view! {
                    <div data-testid="spectra-query-link-notice">
                        <MessageBar intent=MessageBarIntent::Warning>{text}</MessageBar>
                    </div>
                }
            })
            .collect_view()
    };

    let results = move || {
        // Both resources are read here so the results wait for the field list once; it is
        // keyed on the table, so later view and filter changes don't wait on it again.
        let personal: Vec<String> = match fields_res.get() {
            Some(Ok(fields)) => fields
                .into_iter()
                .filter(|f: &ExploreField| f.personal)
                .map(|f| f.name)
                .collect(),
            _ => Vec::new(),
        };
        match explore_res.get() {
            Some(Ok(ExploreData::Rows {
                table,
                start,
                end,
                first_page,
            })) => {
                // The rows already reflect the query's filters; later pages use the same.
                let filters = query.with_untracked(|q| q.filters.clone());
                let fetcher = build_event_log_fetcher(
                    EventLogScope {
                        table,
                        start,
                        end,
                        filters,
                    },
                    Some(first_page.clone()),
                );
                view! {
                    <EventExploreViewport
                        view=EventExploreView::EventLog
                        row_result=Some(first_page)
                        aggregate_result=None
                        group_by_field=None
                        row_fields=Vec::new()
                        column_fields=column_fields.get_untracked()
                        personal=personal
                        event_log_fetcher=Some(fetcher)
                    />
                }
                .into_any()
            }
            Some(Ok(ExploreData::Aggregate(agg))) => {
                // The result already reflects the query; read it untracked so a
                // query edit waits for its own refetch.
                let view = applied_view.get_untracked();
                let spec = query.with_untracked(|q| aggregation_for(q, view));
                let stand_ins = stand_in_fields(&spec, &personal);
                view! {
                    <EventExploreViewport
                        view=view
                        row_result=None
                        aggregate_result=Some(agg)
                        group_by_field=spec.group_by_field
                        row_fields=spec.row_fields
                        column_fields=Vec::new()
                        personal=personal
                        stand_in_fields=stand_ins
                    />
                }
                .into_any()
            }
            Some(Err(e)) if server_fn_is_permission_denied(&e) => {
                view! { <PermissionDeniedState /> }.into_any()
            }
            Some(Err(e)) => view! {
                <MessageBar intent=MessageBarIntent::Error>{e.to_string()}</MessageBar>
            }
            .into_any(),
            None => view! { <EventExploreSkeleton view=applied_view.get_untracked() /> }.into_any(),
        }
    };

    view! {
        <Flex vertical=true gap=SpacingSize::Size120.flex_gap()>
            <Transition fallback=|| ()>{notices}</Transition>
            {move || {
                // Rebuild the controls only when the URL changes from outside.
                link.seed_rev.track();
                let seed = query.get_untracked();
                view! {
                    <EventToolbar
                        link=link
                        seed=seed
                        view=Signal::derive(move || applied_view.get())
                        filters=Signal::derive(move || filters.get())
                        fields=Signal::derive(move || fields.get())
                    />
                }
            }}
            <div
                data-testid="spectra-event-explore-results"
                style="min-height: 0; flex: 1 1 auto;"
            >
                <Transition fallback=move || view! { <EventExploreSkeleton view=applied_view.get_untracked() /> }>
                    {results}
                </Transition>
            </div>
        </Flex>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stand_ins_cover_each_personal_group_once_happy_path() {
        let spec = EventAggregationSpec {
            group_by_field: Some("customer_email".into()),
            row_fields: vec!["customer_email".into(), "region".into()],
            pivot_field: Some("status".into()),
            ..EventAggregationSpec::default()
        };
        assert_eq!(
            stand_in_fields(&spec, &["customer_email".to_string()]),
            vec!["customer_email".to_string()]
        );
    }

    #[test]
    fn plain_groups_need_no_stand_ins_sad_path() {
        let spec = EventAggregationSpec {
            group_by_field: Some("status".into()),
            ..EventAggregationSpec::default()
        };
        assert_eq!(
            stand_in_fields(&spec, &["customer_email".to_string()]),
            Vec::<String>::new()
        );
    }
}

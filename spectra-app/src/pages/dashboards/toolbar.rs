//! The toolbar above a dashboard's sections: range, variables, filters and actions.
//!
//! Every change goes through `on_change` as a new [`ViewState`], which the page writes to the
//! URL. Panels refetch from the URL; the page itself never remounts.

use leptos::prelude::*;
use orbital::components::{SpacingSize, Tag, TagGroup};
use orbital::primitives::{
    Button, ButtonAppearance, Card, CardContent, DateTimeRange, DateTimeRangePicker,
    DatetimeTimezone, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle,
    Field, Flex, FlexAlign, FlexWrap, Input, InputBind, Menu, MenuItem, MenuTrigger,
    OrbitalDateTime, Select, SelectBind, Tooltip,
};
use spectra_backend::dashboards::view::{
    filter_op_key, filter_op_symbol, parse_filter, RangeChoice, ViewState, FILTER_OPS,
};
use spectra_backend::dashboards::{Dashboard, DashboardAccess, DashboardFilter, FilterOp};

use leptos_router::hooks::use_navigate;
use leptos_router::NavigateOptions;

use super::dashboard_edit_path;
use super::edit::PreviewAs;
use crate::explore_time::{default_explore_datetime_range, range_from_datetime_range};
use crate::server::dashboard_variable_values;

const CUSTOM: &str = "custom";

/// The text on a filter tag, such as `status = 500`.
pub(super) fn filter_label(f: &DashboardFilter) -> String {
    format!("{} {} {}", f.field, filter_op_symbol(f.op), f.value)
}

/// A variable Select's options as (value, label): All, then the default and the value in
/// the URL, then the values found in the data, each once.
fn variable_options(known: &[String], from_data: &[String]) -> Vec<(String, String)> {
    let mut options = vec![(String::new(), "All".to_string())];
    for value in known.iter().chain(from_data) {
        if !value.is_empty() && !options.iter().any(|(v, _)| v == value) {
            options.push((value.clone(), value.clone()));
        }
    }
    options
}

fn picker_range(state: &ViewState) -> DateTimeRange {
    match state.range {
        RangeChoice::Custom { from, to } => DateTimeRange::new(
            OrbitalDateTime::from_instant(from, DatetimeTimezone::Local),
            OrbitalDateTime::from_instant(to, DatetimeTimezone::Local),
        ),
        _ => default_explore_datetime_range(),
    }
}

/// The toolbar Card.
#[component]
pub(super) fn DashboardToolbar(
    /// The dashboard shown.
    dashboard: Dashboard,
    /// What the viewer may do with it.
    access: DashboardAccess,
    /// Toolbar state from the URL.
    state: Memo<ViewState>,
    /// Called with the next state; the page writes it to the URL.
    on_change: Callback<ViewState>,
    /// Open the Duplicate dialog.
    on_duplicate: Callback<()>,
    /// Open the Share dialog. Left out on the edit page.
    #[prop(optional)]
    on_share: Option<Callback<()>>,
    /// Open the version history. Left out on the edit page.
    #[prop(optional)]
    on_history: Option<Callback<()>>,
    /// Open the Delete dialog. Left out on the edit page.
    #[prop(optional)]
    on_delete: Option<Callback<()>>,
    /// True while an older version is shown, which can't be edited, shared or deleted.
    #[prop(optional)]
    old_version: bool,
    /// On the edit page: Preview as viewer's choice goes here, and Edit, Share, Duplicate
    /// and the More menu are left out.
    #[prop(optional)]
    on_preview: Option<Callback<PreviewAs>>,
    /// On the edit page: the query permissions the panels need, one Preview as viewer
    /// choice each.
    #[prop(optional)]
    preview_grants: Vec<String>,
) -> impl IntoView {
    let saved_filters = dashboard.filters.clone();
    let update = move |f: &dyn Fn(&mut ViewState)| {
        let mut next = state.get_untracked();
        f(&mut next);
        if next != state.get_untracked() {
            on_change.run(next);
        }
    };

    // Range: a preset applies at once; Custom range shows the picker.
    let range_key = RwSignal::new(state.get_untracked().range.key().to_string());
    let custom = RwSignal::new(Some(picker_range(&state.get_untracked())));
    Effect::new(move |_| {
        let key = range_key.get();
        if let Some(preset) = RangeChoice::preset(&key) {
            update(&|s| s.range = preset);
        }
    });
    Effect::new(move |_| {
        if range_key.get() != CUSTOM {
            return;
        }
        if let Some(range) = custom.get() {
            let (from, to) = range_from_datetime_range(&range);
            if from < to {
                update(&|s| s.range = RangeChoice::Custom { from, to });
            }
        }
    });

    let filters = Memo::new({
        let saved = saved_filters;
        move |_| state.with(|s| s.filters_or(&saved).to_vec())
    });
    let remove_filter = Callback::new(move |index: String| {
        let Ok(index) = index.parse::<usize>() else {
            return;
        };
        let mut next = filters.get_untracked();
        if index < next.len() {
            next.remove(index);
            update(&|s| s.filters = Some(next.clone()));
        }
    });
    let add_open = RwSignal::new(false);
    let add_filter = Callback::new(move |filter: DashboardFilter| {
        let mut next = filters.get_untracked();
        next.push(filter);
        update(&|s| s.filters = Some(next.clone()));
    });

    let variables = dashboard.variables;
    let dashboard_id = dashboard.id.clone();
    let window = Memo::new(move |_| state.with(|s| s.range.window()));
    let builtin = dashboard.read_only;
    let editing = on_preview.is_some();
    let can_edit = access.can_edit && !editing && !old_version;
    let can_share = !builtin && !editing && !old_version && on_share.is_some();
    let can_delete = access.can_delete && !old_version && on_delete.is_some();
    let edit_href = dashboard_edit_path(&dashboard.id);
    let navigate = use_navigate();
    let run = |cb: Option<Callback<()>>| {
        if let Some(cb) = cb {
            cb.run(());
        }
    };

    view! {
        <div id="spectra-dashboard-toolbar" data-testid="spectra-dashboard-toolbar">
            <Card>
                <CardContent>
                    <Flex gap=SpacingSize::Size120.flex_gap() align=FlexAlign::End wrap=FlexWrap::Wrap>
                        <Field label="Time range">
                            <div data-testid="spectra-dashboard-range">
                                <Select bind=SelectBind::new(range_key)>
                                    {RangeChoice::PRESETS.iter().map(|p| view! {
                                        <option value=p.key()>{p.label()}</option>
                                    }).collect_view()}
                                    <option value=CUSTOM>"Custom range"</option>
                                </Select>
                            </div>
                        </Field>
                        <Show when=move || range_key.get() == CUSTOM>
                            <div data-testid="spectra-dashboard-custom-range">
                                <DateTimeRangePicker bind=custom />
                            </div>
                        </Show>
                        {variables.into_iter().map(|var| {
                            let name = var.name.clone();
                            let current = state.with_untracked(|s| s.variables.get(&name).cloned())
                                .or_else(|| var.default.clone())
                                .unwrap_or_default();
                            let selected = RwSignal::new(current.clone());
                            let (effect_name, default) = (name.clone(), var.default.clone());
                            Effect::new(move |_| {
                                let value = selected.get();
                                let name = effect_name.clone();
                                let in_effect = state
                                    .with_untracked(|s| s.variables.get(&name).cloned())
                                    .or_else(|| default.clone())
                                    .unwrap_or_default();
                                if value != in_effect {
                                    update(&|s| {
                                        s.variables.insert(name.clone(), value.clone());
                                    });
                                }
                            });
                            let known: Vec<String> = [var.default, Some(current)]
                                .into_iter()
                                .flatten()
                                .collect();
                            let (values_id, values_name) = (dashboard_id.clone(), name.clone());
                            // Refetches when the range changes, never on a pick.
                            let from_data = LocalResource::new(move || {
                                let (id, name, window) =
                                    (values_id.clone(), values_name.clone(), window.get());
                                async move {
                                    dashboard_variable_values(id, name.clone(), window)
                                        .await
                                        .unwrap_or_else(|e| {
                                            log::warn!("Spectra dashboard: values for ${name} failed: {e}");
                                            Vec::new()
                                        })
                                }
                            });
                            let options = move || {
                                let data = from_data.get().unwrap_or_default();
                                variable_options(&known, &data)
                                    .into_iter()
                                    .map(|(value, label)| view! { <option value=value>{label}</option> })
                                    .collect_view()
                            };
                            let test_id = format!("spectra-dashboard-variable-{name}");
                            view! {
                                <Field label=format!("${name}")>
                                    <div data-testid=test_id>
                                        <Select bind=SelectBind::new(selected)>
                                            {options}
                                        </Select>
                                    </div>
                                </Field>
                            }
                        }).collect_view()}
                        <div data-testid="spectra-dashboard-filters">
                            <Flex gap=SpacingSize::Size80.flex_gap() align=FlexAlign::Center wrap=FlexWrap::Wrap>
                                <TagGroup dismissible=true on_dismiss=move |index: String| remove_filter.run(index)>
                                    {move || filters.get().into_iter().enumerate().map(|(i, f)| {
                                        let label = filter_label(&f);
                                        view! {
                                            <Tag value=i.to_string() dismiss_label=format!("Remove filter {label}")>
                                                {label.clone()}
                                            </Tag>
                                        }
                                    }).collect_view()}
                                </TagGroup>
                                <span data-testid="spectra-dashboard-add-filter">
                                    <Button
                                        appearance=ButtonAppearance::Subtle
                                        icon=icondata::AiPlusOutlined
                                        on_click=Callback::new(move |_| add_open.set(true))
                                    >
                                        "Add filter"
                                    </Button>
                                </span>
                            </Flex>
                        </div>
                        <Flex gap=SpacingSize::Size80.flex_gap() align=FlexAlign::Center>
                            {can_edit.then(|| view! {
                                <span data-testid="spectra-dashboard-edit">
                                    <Button
                                        icon=icondata::AiEditOutlined
                                        on_click=Callback::new(move |_| {
                                            navigate(&edit_href, NavigateOptions::default());
                                        })
                                    >
                                        "Edit"
                                    </Button>
                                </span>
                            })}
                            {can_share.then(|| view! {
                                <span data-testid="spectra-dashboard-share">
                                    <Button
                                        icon=icondata::AiShareAltOutlined
                                        on_click=Callback::new(move |_| run(on_share))
                                    >
                                        "Share"
                                    </Button>
                                </span>
                            })}
                            {on_preview.map(|on_preview| view! {
                                <PreviewAsViewerMenu on_preview=on_preview grants=preview_grants.clone() />
                            })}
                            {(!can_edit && !editing).then(|| view! {
                                <span data-testid="spectra-dashboard-duplicate">
                                    <Button on_click=Callback::new(move |_| on_duplicate.run(()))>
                                        "Duplicate"
                                    </Button>
                                </span>
                            })}
                            {(!editing).then(|| view! {
                            <Menu
                                data_testid="spectra-dashboard-more"
                                on_select=move |action: &str| match action {
                                    "duplicate" => on_duplicate.run(()),
                                    "history" => run(on_history),
                                    "delete" => run(on_delete),
                                    _ => {}
                                }
                            >
                                <MenuTrigger slot>
                                    <Button
                                        appearance=ButtonAppearance::Subtle
                                        icon=icondata::AiMoreOutlined
                                        attr:aria-label="More actions"
                                    />
                                </MenuTrigger>
                                <MenuItem value="duplicate">"Duplicate"</MenuItem>
                                {(!builtin && on_history.is_some()).then(|| view! {
                                    <MenuItem value="history">"Version history"</MenuItem>
                                })}
                                {can_delete.then(|| view! {
                                    <MenuItem value="delete">"Delete"</MenuItem>
                                })}
                            </Menu>
                            })}
                        </Flex>
                    </Flex>
                </CardContent>
            </Card>
            <AddFilterDialog open=add_open on_add=add_filter />
        </div>
    }
}

/// Preview as viewer: everything a viewer with every grant sees, or what a viewer lacking
/// one query permission sees.
#[component]
fn PreviewAsViewerMenu(on_preview: Callback<PreviewAs>, grants: Vec<String>) -> impl IntoView {
    let choices = StoredValue::new(grants.clone());
    view! {
        <Menu
            data_testid="spectra-dashboard-preview"
            on_select=move |choice: String| {
                if choice == "all" {
                    on_preview.run(PreviewAs::EveryGrant);
                } else if let Some(grant) = choice.strip_prefix("without:") {
                    if choices.with_value(|g| g.iter().any(|x| x == grant)) {
                        on_preview.run(PreviewAs::Without(grant.to_string()));
                    }
                }
            }
        >
            <MenuTrigger slot>
                <Button icon=icondata::AiEyeOutlined>"Preview as viewer"</Button>
            </MenuTrigger>
            <MenuItem value="all".to_string()>"A viewer with every grant"</MenuItem>
            {grants.into_iter().map(|grant| view! {
                <MenuItem value=format!("without:{grant}")>{format!("A viewer without {grant}")}</MenuItem>
            }).collect_view()}
        </Menu>
    }
}

/// Field, condition and value for a new filter.
#[component]
fn AddFilterDialog(open: RwSignal<bool>, on_add: Callback<DashboardFilter>) -> impl IntoView {
    let field = RwSignal::new(String::new());
    let op = RwSignal::new(filter_op_key(FilterOp::Eq).to_string());
    let value = RwSignal::new(String::new());
    let parsed = Memo::new(move |_| {
        parse_filter(&format!(
            "{}:{}:{}",
            field.get().trim(),
            op.get(),
            value.get()
        ))
    });
    let on_submit = Callback::new(move |_| {
        if let Some(filter) = parsed.get_untracked() {
            on_add.run(filter);
            field.set(String::new());
            value.set(String::new());
            open.set(false);
        }
    });
    view! {
        <Dialog open=open>
            <DialogSurface>
                <div data-testid="spectra-dashboard-add-filter-dialog">
                    <DialogBody>
                        <DialogTitle>"Add filter"</DialogTitle>
                        <DialogContent>
                            <Flex vertical=true gap=SpacingSize::Size120.flex_gap()>
                                <Field label="Field" required=true>
                                    <div data-testid="spectra-add-filter-field">
                                        <Input bind=InputBind::new(field) />
                                    </div>
                                </Field>
                                <Field label="Condition">
                                    <div data-testid="spectra-add-filter-op">
                                        <Select bind=SelectBind::new(op)>
                                            {FILTER_OPS.iter().map(|o| view! {
                                                <option value=filter_op_key(*o)>{filter_op_symbol(*o)}</option>
                                            }).collect_view()}
                                        </Select>
                                    </div>
                                </Field>
                                <Field label="Value">
                                    <div data-testid="spectra-add-filter-value">
                                        <Input bind=InputBind::new(value) />
                                    </div>
                                </Field>
                            </Flex>
                        </DialogContent>
                        <DialogActions>
                            <Button on_click=Callback::new(move |_| open.set(false))>"Cancel"</Button>
                            <span data-testid="spectra-add-filter-submit">
                                <Button
                                    appearance=ButtonAppearance::Primary
                                    disabled=Signal::derive(move || parsed.get().is_none())
                                    on_click=on_submit
                                >
                                    "Add"
                                </Button>
                            </span>
                        </DialogActions>
                    </DialogBody>
                </div>
            </DialogSurface>
        </Dialog>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variable_options_list_all_known_then_data_values_once() {
        let known = ["eu-west".to_string(), "eu-west".to_string()];
        let data = ["us-east".to_string(), "eu-west".to_string(), String::new()];
        let values: Vec<String> = variable_options(&known, &data)
            .into_iter()
            .map(|(value, _)| value)
            .collect();
        assert_eq!(values, ["", "eu-west", "us-east"]);
        assert_eq!(variable_options(&[], &[])[0].1, "All");
    }

    #[test]
    fn filter_label_uses_the_symbol() {
        let f = DashboardFilter {
            field: "status".into(),
            op: FilterOp::Ne,
            value: "500".into(),
        };
        assert_eq!(filter_label(&f), "status ≠ 500");
    }
}

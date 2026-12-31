//! Add filter: a field, a comparison that fits the field's type, and a value.

use leptos::prelude::*;
use orbital::components::{Caption1, SpacingSize};
use orbital::primitives::{
    Button, ButtonAppearance, Field, Flex, FlexAlign, FlexWrap, Input, InputBind, Select,
    SelectBind,
};
use spectra_backend::{ExploreField, FieldKind, FilterOp, LinkFilter};

/// Comparisons offered for a field. A personal field shows as `***`, so it can only be
/// tested on whether it's set.
#[must_use]
pub const fn operators_for(kind: FieldKind, personal: bool) -> &'static [FilterOp] {
    if personal {
        return &[FilterOp::NotEmpty, FilterOp::Empty];
    }
    match kind {
        FieldKind::Number => &[
            FilterOp::Eq,
            FilterOp::Ne,
            FilterOp::Gt,
            FilterOp::Lt,
            FilterOp::Ge,
            FilterOp::Le,
            FilterOp::NotEmpty,
            FilterOp::Empty,
        ],
        FieldKind::Text => &[
            FilterOp::Eq,
            FilterOp::Ne,
            FilterOp::Contains,
            FilterOp::Starts,
            FilterOp::Ends,
            FilterOp::NotEmpty,
            FilterOp::Empty,
        ],
        FieldKind::Bool => &[FilterOp::Eq, FilterOp::NotEmpty, FilterOp::Empty],
    }
}

/// Words for a comparison in the Is Select.
#[must_use]
pub const fn operator_label(op: FilterOp) -> &'static str {
    match op {
        FilterOp::Eq => "equal to",
        FilterOp::Ne => "not equal to",
        FilterOp::Contains => "contains",
        FilterOp::Starts => "starts with",
        FilterOp::Ends => "ends with",
        FilterOp::Gt => "more than",
        FilterOp::Lt => "less than",
        FilterOp::Ge => "at least",
        FilterOp::Le => "at most",
        FilterOp::NotEmpty => "set",
        FilterOp::Empty => "not set",
    }
}

const fn takes_value(op: FilterOp) -> bool {
    !matches!(op, FilterOp::Empty | FilterOp::NotEmpty)
}

/// A filter as its Tag reads: `status = failed`, `amount_cents > 20000`,
/// `customer_email is set`.
#[must_use]
pub fn filter_label(filter: &LinkFilter) -> String {
    let field = &filter.field;
    let value = &filter.value;
    match filter.op {
        FilterOp::Eq => format!("{field} = {value}"),
        FilterOp::Ne => format!("{field} ≠ {value}"),
        FilterOp::Gt => format!("{field} > {value}"),
        FilterOp::Lt => format!("{field} < {value}"),
        FilterOp::Ge => format!("{field} ≥ {value}"),
        FilterOp::Le => format!("{field} ≤ {value}"),
        FilterOp::Contains => format!("{field} contains {value}"),
        FilterOp::Starts => format!("{field} starts with {value}"),
        FilterOp::Ends => format!("{field} ends with {value}"),
        FilterOp::NotEmpty => format!("{field} is set"),
        FilterOp::Empty => format!("{field} is not set"),
    }
}

/// The filter the form describes, or `None` while it isn't complete: a comparison the
/// field doesn't offer, a missing value, or a number field given something else.
#[must_use]
pub fn build_filter(field: &ExploreField, op: FilterOp, value: &str) -> Option<LinkFilter> {
    if !operators_for(field.kind, field.personal).contains(&op) {
        return None;
    }
    let value = value.trim();
    let value = if takes_value(op) {
        if value.is_empty() {
            return None;
        }
        match field.kind {
            FieldKind::Number if value.parse::<f64>().is_err() => return None,
            FieldKind::Bool if value != "true" && value != "false" => return None,
            _ => value.to_string(),
        }
    } else {
        String::new()
    };
    Some(LinkFilter {
        field: field.name.clone(),
        op,
        value,
    })
}

fn op_from_token(token: &str) -> Option<FilterOp> {
    FilterOp::ALL.into_iter().find(|op| op.token() == token)
}

/// Field, comparison and value for a new filter, with Add.
#[component]
pub fn AddFilter(
    /// The table's fields.
    #[prop(into)]
    fields: Signal<Vec<ExploreField>>,
    /// Called with the finished filter.
    on_add: Callback<LinkFilter>,
) -> impl IntoView {
    let field_name = RwSignal::new(String::new());
    let op = RwSignal::new(String::new());
    let value = RwSignal::new(String::new());
    let field = Memo::new(move |_| {
        let name = field_name.get();
        fields.with(|f| f.iter().find(|x| x.name == name).cloned())
    });

    // A new field starts on its first comparison and an empty value (`true` for a flag).
    Effect::new(move |_| {
        let picked = field.get();
        let first = picked
            .as_ref()
            .and_then(|f| operators_for(f.kind, f.personal).first().copied());
        op.set(first.map_or_else(String::new, |o| o.token().to_string()));
        let is_bool = picked.is_some_and(|f| f.kind == FieldKind::Bool);
        value.set(if is_bool { "true" } else { "" }.to_string());
    });

    let parsed = Memo::new(move |_| {
        let f = field.get()?;
        let o = op_from_token(&op.get())?;
        build_filter(&f, o, &value.get())
    });
    let add = Callback::new(move |_| {
        if let Some(filter) = parsed.get_untracked() {
            on_add.run(filter);
            field_name.set(String::new());
        }
    });

    let field_select = move || {
        let options = fields.get();
        view! {
            <Select bind=SelectBind::new(field_name)>
                <option value="">"Pick a field"</option>
                {options.into_iter().map(|f| {
                    let label = if f.personal {
                        format!("{} (personal)", f.name)
                    } else {
                        f.name.clone()
                    };
                    view! { <option value=f.name>{label}</option> }
                }).collect_view()}
            </Select>
        }
    };
    let op_select = move || {
        let ops = field
            .get()
            .map_or(&[][..], |f| operators_for(f.kind, f.personal));
        view! {
            <Select bind=SelectBind::new(op)>
                {ops.iter().map(|o| view! {
                    <option value=o.token()>{operator_label(*o)}</option>
                }).collect_view()}
            </Select>
        }
    };
    let value_control = move || {
        let shows = op_from_token(&op.get()).is_some_and(takes_value);
        if !shows {
            return ().into_any();
        }
        let control = if field.get().is_some_and(|f| f.kind == FieldKind::Bool) {
            view! {
                <Select bind=SelectBind::new(value)>
                    <option value="true">"true"</option>
                    <option value="false">"false"</option>
                </Select>
            }
            .into_any()
        } else {
            view! { <Input bind=InputBind::new(value) /> }.into_any()
        };
        view! {
            <Field label="Value">
                <div data-testid="spectra-add-filter-value">{control}</div>
            </Field>
        }
        .into_any()
    };
    let personal_note = move || {
        field.get().filter(|f| f.personal).map(|f| {
            view! {
                <span data-testid="spectra-add-filter-personal-note">
                    <Caption1>
                        {format!("{} is personal, so it can only be filtered on whether it is set.", f.name)}
                    </Caption1>
                </span>
            }
        })
    };

    view! {
        <div data-testid="spectra-add-filter">
            <Flex vertical=true gap=SpacingSize::Size80.flex_gap()>
                <Flex gap=SpacingSize::Size80.flex_gap() align=FlexAlign::End wrap=FlexWrap::Wrap>
                    <Field label="Field">
                        <div data-testid="spectra-add-filter-field">{field_select}</div>
                    </Field>
                    <Field label="Is">
                        <div data-testid="spectra-add-filter-op">{op_select}</div>
                    </Field>
                    {value_control}
                    <span data-testid="spectra-add-filter-submit">
                        <Button
                            appearance=ButtonAppearance::Primary
                            disabled=Signal::derive(move || parsed.get().is_none())
                            on_click=add
                        >
                            "Add"
                        </Button>
                    </span>
                </Flex>
                {personal_note}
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

    #[test]
    fn operators_fit_the_field_type_happy_path() {
        let number = operators_for(FieldKind::Number, false);
        assert!(number.contains(&FilterOp::Gt) && !number.contains(&FilterOp::Contains));
        let text = operators_for(FieldKind::Text, false);
        assert!(text.contains(&FilterOp::Contains) && !text.contains(&FilterOp::Gt));
        assert!(!operators_for(FieldKind::Bool, false).contains(&FilterOp::Gt));
    }

    #[test]
    fn personal_fields_filter_only_on_presence_sad_path() {
        for kind in [FieldKind::Number, FieldKind::Text, FieldKind::Bool] {
            assert_eq!(
                operators_for(kind, true),
                &[FilterOp::NotEmpty, FilterOp::Empty]
            );
        }
        let email = field("customer_email", FieldKind::Text, true);
        assert_eq!(build_filter(&email, FilterOp::Eq, "ines@example.com"), None);
        assert_eq!(
            build_filter(&email, FilterOp::NotEmpty, "ignored"),
            Some(LinkFilter {
                field: "customer_email".into(),
                op: FilterOp::NotEmpty,
                value: String::new(),
            })
        );
    }

    #[test]
    fn values_are_checked_against_the_type_sad_path() {
        let amount = field("amount_cents", FieldKind::Number, false);
        assert_eq!(build_filter(&amount, FilterOp::Gt, "lots"), None);
        assert_eq!(build_filter(&amount, FilterOp::Gt, "  "), None);
        assert_eq!(
            build_filter(&amount, FilterOp::Gt, " 20000 ").map(|f| f.value),
            Some("20000".into())
        );
        let flag = field("retried", FieldKind::Bool, false);
        assert_eq!(build_filter(&flag, FilterOp::Eq, "yes"), None);
        assert!(build_filter(&flag, FilterOp::Eq, "false").is_some());
    }

    #[test]
    fn labels_read_like_the_tags_happy_path() {
        let f = |op, value: &str| LinkFilter {
            field: "status".into(),
            op,
            value: value.into(),
        };
        assert_eq!(filter_label(&f(FilterOp::Eq, "failed")), "status = failed");
        assert_eq!(filter_label(&f(FilterOp::Ge, "3")), "status ≥ 3");
        assert_eq!(filter_label(&f(FilterOp::NotEmpty, "")), "status is set");
        assert_eq!(filter_label(&f(FilterOp::Empty, "")), "status is not set");
        assert_eq!(operator_label(FilterOp::Gt), "more than");
    }
}

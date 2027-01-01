//! The window both explorers query: a preset that ends now, or a custom range.

use chrono::{DateTime, Utc};
use leptos::prelude::*;
use orbital::primitives::{DateTimeRangePicker, Field, Select, SelectBind};
use spectra_backend::{QueryWindow, WindowPreset};

use crate::explore_time::{
    same_picked_range, window_datetime_range, window_from_datetime_range, ExploreLinkState,
};

/// Select value for the custom range.
const CUSTOM: &str = "custom";

/// Label for a preset in the window Select.
#[must_use]
pub const fn preset_label(preset: WindowPreset) -> &'static str {
    match preset {
        WindowPreset::Minutes15 => "Last 15 minutes",
        WindowPreset::Hour1 => "Last hour",
        WindowPreset::Hours6 => "Last 6 hours",
        WindowPreset::Hours24 => "Last 24 hours",
        WindowPreset::Days7 => "Last 7 days",
    }
}

/// Select value for `window`: the preset's URL token, or `custom` for a fixed range.
#[must_use]
pub fn window_key(window: QueryWindow) -> String {
    match window {
        QueryWindow::Last(preset) => preset.token().to_string(),
        QueryWindow::Range { .. } => CUSTOM.to_string(),
    }
}

/// Window for a Select value. Picking Custom range keeps a range already in place and
/// otherwise pins the current window's bounds, so the URL carries `from=`/`to=` at once.
#[must_use]
pub fn window_for_key(key: &str, current: QueryWindow, now: DateTime<Utc>) -> Option<QueryWindow> {
    if key == CUSTOM {
        return Some(match current {
            QueryWindow::Range { .. } => current,
            QueryWindow::Last(_) => {
                let (from, to) = current.bounds(now);
                let whole = |t: DateTime<Utc>| {
                    DateTime::<Utc>::from_timestamp(t.timestamp(), 0).unwrap_or(t)
                };
                QueryWindow::Range {
                    from: whole(from),
                    to: whole(to),
                }
            }
        });
    }
    WindowPreset::ALL
        .into_iter()
        .find(|p| p.token() == key)
        .map(QueryWindow::Last)
}

/// Window Select (presets and Custom range) that writes `window=` or `from=`/`to=` to the
/// URL as soon as it changes. Custom range shows a from/to picker beside the Select.
///
/// Starts from `seed`; the explorer rebuilds it when the URL changes from outside.
#[component]
pub fn TimeWindowPicker(
    /// URL state the picker writes to.
    link: ExploreLinkState,
    /// Window the picker starts from.
    seed: QueryWindow,
) -> impl IntoView {
    let key = RwSignal::new(window_key(seed));
    let seeded_range = window_datetime_range(seed);
    let range = RwSignal::new(Some(seeded_range.clone()));
    let synced_range = StoredValue::new(seeded_range);

    Effect::new(move |_| {
        let key = key.get();
        let current = link.latest().map_or(seed, |l| l.window);
        let Some(window) = window_for_key(&key, current, Utc::now()) else {
            return;
        };
        if key == CUSTOM {
            let picked = window_datetime_range(window);
            synced_range.set_value(picked.clone());
            range.set(Some(picked));
        }
        link.update(|l| l.window = window);
    });

    Effect::new(move |_| {
        let Some(picked) = range.get() else {
            return;
        };
        if key.get_untracked() != CUSTOM
            || synced_range.with_value(|synced| same_picked_range(synced, &picked))
        {
            return;
        }
        let window = window_from_datetime_range(&picked);
        synced_range.set_value(picked);
        link.update(|l| l.window = window);
    });

    view! {
        <Field label="Window">
            <div id="spectra-time-window" data-testid="spectra-time-window">
                <Select bind=SelectBind::new(key)>
                    {WindowPreset::ALL.into_iter().map(|p| view! {
                        <option value=p.token()>{preset_label(p)}</option>
                    }).collect_view()}
                    <option value=CUSTOM>"Custom range"</option>
                </Select>
            </div>
        </Field>
        <Show when=move || key.get() == CUSTOM>
            <Field label="From and to">
                <div data-testid="spectra-time-window-range">
                    <DateTimeRangePicker bind=range />
                </div>
            </Field>
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ts(secs: i64) -> DateTime<Utc> {
        DateTime::<Utc>::from_timestamp(secs, 0).unwrap()
    }

    #[test]
    fn presets_map_to_their_tokens_happy_path() {
        for preset in WindowPreset::ALL {
            let key = window_key(QueryWindow::Last(preset));
            assert_eq!(
                window_for_key(&key, QueryWindow::default(), ts(0)),
                Some(QueryWindow::Last(preset))
            );
        }
        assert_eq!(preset_label(WindowPreset::Minutes15), "Last 15 minutes");
    }

    #[test]
    fn custom_pins_a_preset_to_whole_second_bounds_happy_path() {
        let now = DateTime::<Utc>::from_timestamp(1_700_003_600, 400_000_000).unwrap();
        assert_eq!(
            window_for_key(CUSTOM, QueryWindow::Last(WindowPreset::Hour1), now),
            Some(QueryWindow::Range {
                from: ts(1_700_000_000),
                to: ts(1_700_003_600),
            })
        );
    }

    #[test]
    fn range_link_opens_as_custom_and_keeps_its_range_happy_path() {
        let range = QueryWindow::Range {
            from: ts(10),
            to: ts(20),
        };
        assert_eq!(window_key(range), CUSTOM);
        assert_eq!(window_for_key(CUSTOM, range, ts(99)), Some(range));
    }

    #[test]
    fn unknown_key_changes_nothing_sad_path() {
        assert_eq!(window_for_key("2h", QueryWindow::default(), ts(0)), None);
        assert_eq!(window_for_key("", QueryWindow::default(), ts(0)), None);
    }
}

use leptos::prelude::*;
use orbital_datatable::{
    DataTable, DataTableColumnDef, DataTableFeatures, DataTableHeaderChromeConfig, DataTableSource,
    DataTableToolbarConfig, PageFetcher, PagingMode,
};
use spectra_core::EventQueryResult;

use super::event_grid_mapper::to_row_models;
use super::event_log_paging::EVENT_LOG_PAGE_SIZE;

/// Header for a column: a personal field reads "`field` (masked)", since its cells show `***`.
#[must_use]
pub fn column_header(field: &str, header: &str, personal: &[String]) -> String {
    if personal.iter().any(|p| p == field) {
        format!("{header} (masked)")
    } else {
        header.to_string()
    }
}

/// Filters live in the explorer's toolbar, so the grid keeps only Columns and Export.
const fn toolbar() -> DataTableToolbarConfig {
    DataTableToolbarConfig {
        quick_search: false,
        filter_panel: false,
        column_picker: true,
        pivot: false,
        export_menu: true,
    }
}

fn header_chrome() -> DataTableHeaderChromeConfig {
    DataTableHeaderChromeConfig {
        column_filter_button: false,
        ..DataTableHeaderChromeConfig::default()
    }
}

/// The event explorer's Rows view.
#[component]
#[allow(clippy::needless_pass_by_value)]
pub fn SpectraEventDataGrid(
    /// Event log query result (rows + columns). When `None`, `column_fields` supplies columns.
    #[prop(default = None)]
    result: Option<EventQueryResult>,
    /// Column field/header pairs when `result` is `None`.
    #[prop(default = Vec::new())]
    column_fields: Vec<(String, String)>,
    /// Personal fields. Their cells arrive masked and their headers say so.
    #[prop(default = Vec::new())]
    personal: Vec<String>,
    /// Server page fetcher for the event log. When set, the table pages and sorts on the
    /// server and `result` rows are ignored.
    #[prop(default = None)]
    fetcher: Option<PageFetcher>,
) -> impl IntoView {
    let pairs: Vec<(String, String)> = result.as_ref().map_or(column_fields, |result| {
        result
            .columns
            .iter()
            .map(|c| (c.field.clone(), c.header_name.clone()))
            .collect()
    });
    let columns: Vec<DataTableColumnDef> = pairs
        .iter()
        .map(|(field, header)| {
            DataTableColumnDef::new(field, column_header(field, header, &personal))
        })
        .collect();

    if let Some(fetcher) = fetcher {
        let data_source = DataTableSource::Server {
            fetcher,
            page_size: EVENT_LOG_PAGE_SIZE,
        };
        view! {
            <div data-testid="spectra-event-data-grid">
                <DataTable
                    columns=columns
                    data_source=data_source
                    sortable=true
                    features=DataTableFeatures::empty()
                    toolbar_config=toolbar()
                    header_chrome=header_chrome()
                    paging=PagingMode::Paged
                />
            </div>
        }
        .into_any()
    } else {
        let rows = result
            .as_ref()
            .map_or_else(Vec::new, |r| to_row_models(&r.rows, &r.columns));
        view! {
            <div data-testid="spectra-event-data-grid">
                <DataTable
                    columns=columns
                    items=RwSignal::new(rows)
                    sortable=true
                    features=DataTableFeatures::empty()
                    toolbar_config=toolbar()
                    header_chrome=header_chrome()
                    paging=PagingMode::Paged
                />
            </div>
        }
        .into_any()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn personal_column_is_headed_masked_happy_path() {
        let personal = vec!["customer_email".to_string()];
        assert_eq!(
            column_header("customer_email", "customer_email", &personal),
            "customer_email (masked)"
        );
    }

    #[test]
    fn plain_column_keeps_its_header_sad_path() {
        assert_eq!(column_header("status", "status", &[]), "status");
        assert_eq!(
            column_header("ts", "ts", &["customer_email".to_string()]),
            "ts"
        );
    }
}

//! Viewing a saved dashboard: the toolbar state kept in the URL, the query behind each
//! panel, and how personal fields are hidden.
//!
//! Everything here is plain data in and out, so the page, the server functions and the tests
//! share one definition. The server functions in `spectra-app` call
//! [`event_aggregate_request`], [`event_rows_query`] and [`metrics_query`] after the per-table
//! Gauge check, then [`mask_rows`] and [`stand_in_labels`] before anything leaves the server.

mod masking;
mod query;
mod state;

pub use masking::*;
pub use query::*;
pub use state::*;

#[cfg(test)]
mod test_support {
    //! Panels and dashboards the view tests build on.

    use chrono::{DateTime, TimeZone, Utc};

    use crate::dashboards::{
        ChartKind, Dashboard, DashboardFilter, FilterOp, Layout, Panel, PanelSource, Section,
        Variable,
    };

    pub fn panel(source: PanelSource, chart: ChartKind) -> Panel {
        Panel {
            id: "p1".into(),
            title: "Checkouts".into(),
            source,
            chart,
            measure: None,
            bucket: None,
            group_by: Vec::new(),
            filters: Vec::new(),
            table: None,
            layout: Layout {
                col: 0,
                span: 6,
                row: 0,
                height: 4,
            },
            keep_window: None,
        }
    }

    pub fn event(table: &str, chart: ChartKind) -> Panel {
        panel(
            PanelSource::EventTable {
                table: table.into(),
            },
            chart,
        )
    }

    pub fn dashboard(panels: Vec<Panel>) -> Dashboard {
        Dashboard {
            id: "d1".into(),
            title: "Checkout health".into(),
            description: String::new(),
            owner: Some("u1".into()),
            read_only: false,
            sections: vec![Section {
                id: "s1".into(),
                title: String::new(),
                collapsed: false,
                panels,
            }],
            variables: vec![Variable {
                name: "host".into(),
                field: "host".into(),
                default: None,
            }],
            filters: vec![DashboardFilter {
                field: "status".into(),
                op: FilterOp::Eq,
                value: "500".into(),
            }],
            version: 3,
            updated_at: Utc::now(),
        }
    }

    pub fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 23, 12, 0, 0).unwrap()
    }
}

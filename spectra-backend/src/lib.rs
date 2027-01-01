//! Pure backend contracts for the Spectra ops UI server surface.
//!
//! Validation, catalog helpers, and empty explore-query payloads that `spectra-app`
//! `#[server]` functions call after resolving Higgs request context. Keeps schema list/detail
//! and explore result shapes unit-testable without a Leptos host or UI graph.
//!
//! ## Features
//!
//! - **Query name validation** — Reject blank, oversized, or path-unsafe table and metric
//!   names before Gauge permission checks or explore queries.
//!   [Get started](#validate-query-names)
//! - **Catalog and explore queries** — Schema list/detail helpers, live explore queries
//!   against the host's Spectra router, and empty-result shape fixtures.
//!   [Get started](#catalog-and-stubs)
//! - **Gauge permission names** — Format per-table `spectra.query.{table}` strings via
//!   [`spectra_query_permission_name`].
//! - **Saved dashboards** — [`dashboards`] types for dashboards, sections and panels (always
//!   built), plus the Valence store in `dashboards::store` behind the `ssr` feature: versions,
//!   favourites, and sharing through each dashboard's Gauge permissions. The code presets show
//!   up as read-only built-ins via [`builtin_dashboards`].
//! - **Ops path encoding** — Percent-encode path segments for `/spectra` hrefs via
//!   [`encode_ops_path_segment`], [`spectra_schema_path`], [`spectra_schema_explore_path`],
//!   and [`spectra_metric_explore_path`].
//! - **Query links** — Write an explore query as a URL and read it back with
//!   [`QueryLink::encode`] and [`QueryLink::decode`], then check its fields against a schema
//!   with [`query_url::resolve`].
//!   [Get started](#query-links)
//!
//! ## Validate query names
//!
//! Explore and schema-detail lookups reject names that would break routing or smuggle path
//! segments into Gauge checks. [`validate_spectra_query_name`] runs before `spectra-app`
//! server functions call catalog or explore helpers — call it in custom wrappers when you add
//! new read paths that accept table or metric parameters.
//!
//! **Prerequisites:** None beyond importing this crate; validators are synchronous and return
//! [`SpectraQueryNameError`] on failure.
//!
//! ```rust,ignore
//! use spectra_backend::{
//!     validate_spectra_query_name, SpectraQueryNameError, MAX_SPECTRA_QUERY_NAME_CHARS,
//! };
//!
//! validate_spectra_query_name("ops.events").expect("valid table");
//! assert_eq!(
//!     validate_spectra_query_name("").unwrap_err(),
//!     SpectraQueryNameError::EmptyTableName
//! );
//! assert_eq!(MAX_SPECTRA_QUERY_NAME_CHARS, 256);
//! ```
//!
//! On success validators return `Ok(())` and the trimmed name is safe for permission checks.
//! Blank, oversized, control-character, slash, backslash, or `.` / `..` names map to typed
//! [`SpectraQueryNameError`] variants with operator-facing messages.
//!
//! ## Catalog and stubs
//!
//! Catalog helpers list registered schemas and resolve detail metadata.
//! [`schema_metadata_list`] and [`schema_metadata_detail`] back schema index/detail pages.
//! The explore server functions call [`execute_event_query`], [`execute_event_aggregate`] and
//! [`execute_metrics_query`] against the host's Spectra router. For event logs,
//! `EventQueryResult::row_count` is the total of matching rows across all pages (from
//! [`count_matching_events`]), not the length of the returned page. If the count query fails,
//! it falls back to the rows seen through the current page.
//!
//! [`empty_event_query_result`], [`empty_event_aggregate_result`], and
//! [`empty_metrics_query_result`] build empty results with stable column metadata, for tests
//! and for callers that need a result shape without querying.
//!
//! **Prerequisites:** Catalog helpers delegate to `spectra-core` registry functions — they do
//! not perform network IO. The `empty_*` helpers are synchronous and ignore query parameters
//! except where noted. The `execute_*` helpers are async and need a `SpectraRouter`.
//!
//! ```rust,ignore
//! use spectra_backend::{
//!     schema_metadata_list, schema_metadata_detail,
//!     empty_event_query_result, empty_metrics_query_result,
//! };
//!
//! let schemas = schema_metadata_list();
//! let first_name = schemas.first().map(|s| s.table_or_metric.as_str());
//! assert_eq!(first_name, Some("ops.events"));
//!
//! let detail = schema_metadata_detail("ops.events");
//! assert_eq!(detail.as_ref().map(|d| d.table_or_metric.as_str()), Some("ops.events"));
//!
//! let events = empty_event_query_result("ops.events");
//! assert_eq!(events.row_count, 0);
//!
//! let metrics = empty_metrics_query_result();
//! assert_eq!(metrics.series.len(), 0);
//! ```
//!
//! On success catalog helpers return registered schema rows or `None` when a name is unknown;
//! the `empty_*` helpers return empty vectors with stable column metadata.
//!
//! ## Query links
//!
//! A query link carries a whole explore query: the table or metric, the window, the view,
//! and the measure, grouping, bucket and filters. The explorers keep their state in it, so
//! the address bar is always the current query, and a dashboard panel can be built from a
//! pasted one.
//!
//! **Prerequisites:** None; encoding and decoding are synchronous and do no IO. Checking a
//! link's fields needs the schema from [`schema_metadata_detail`].
//!
//! ```rust,ignore
//! use spectra_backend::{FilterOp, LinkFilter, QueryLink, QueryView};
//!
//! let mut link = QueryLink::event("checkout_event");
//! link.view = Some(QueryView::Log);
//! link.filters.push(LinkFilter { field: "status".into(), op: FilterOp::Eq, value: "failed".into() });
//! let url = link.encode();
//! assert_eq!(url, "/spectra/schema/checkout_event/explore?window=1h&view=log&f=status:eq:failed");
//!
//! let decoded = QueryLink::decode(&format!("https://ops.example.com{url}&utm_source=chat"))?;
//! assert_eq!(decoded.link, link);
//! assert_eq!(decoded.ignored_keys, vec!["utm_source"]);
//!
//! if let Some(schema) = schema_metadata_detail("checkout_event") {
//!     let checked = decoded.resolve(&schema);
//!     // Fields the table doesn't have are listed here; they stay in the query.
//!     println!("{:?}", checked.unknown_fields);
//! }
//! ```
//!
//! A path that isn't a Spectra explore path, or a malformed value, returns a
//! [`QueryLinkError`]. Unknown keys don't fail the decode; they're listed in
//! `ignored_keys`.
//!
//! ## Examples
//!
//! Start with [Validate query names](#validate-query-names). This crate's unit and integ suites
//! are listed in `docs/VERIFICATION.md`. Runnable host: `examples/protected-spectra-host`
//! (inventory `spectra` / `/spectra`).

mod callsite_graph;
mod dashboard;
mod dashboard_presets;
pub mod dashboards;
mod explore_fields;
#[cfg(feature = "ssr")]
pub mod generated;
mod query_live;
pub mod query_url;

pub use callsite_graph::{
    execute_callsite_graph, fold_callsites, fold_metric_callsites, CallsiteGraph, CallsiteScope,
    EmitSite, EmptyReason, SiteKind,
};

pub use dashboard::{
    dashboard_catalog_summary, DashboardCatalogSummary, DEFAULT_RECENT_SCHEMA_LIMIT,
};
pub use dashboard_presets::{
    builtin_dashboard, builtin_dashboards, dashboard_preset, dashboard_presets,
    spectra_dashboard_path, DashboardPanel, DashboardPreset,
};
pub use explore_fields::{
    explore_fields, personal_quick_search, personal_value_filter, stand_in_aggregate, ExploreField,
    FieldKind,
};
mod ops_error;
pub use ops_error::{
    is_permission_denied_message, SpectraOpsError, AUTH_REQUIRED_MESSAGE,
    BACKEND_NOT_INSTALLED_MESSAGE, PERMISSION_DENIED_PREFIX,
};
pub use query_live::{
    count_matching_events, execute_event_aggregate, execute_event_query, execute_metrics_query,
};
pub use query_url::{
    Decoded, FilterOp, LinkFilter, QueryBucket, QueryLink, QueryLinkError, QueryMeasure, QuerySort,
    QuerySource, QueryView, QueryWindow, WindowPreset,
};

use spectra_core::{
    list_schemas, rows_to_event_result, schema_detail, EventAggregateResult, EventQueryResult,
    MetricsQueryResult, SchemaDetailDto, SchemaListItem,
};

/// Maximum Unicode scalar count for table/metric names accepted by explore and
/// schema detail lookups.
pub const MAX_SPECTRA_QUERY_NAME_CHARS: usize = 256;

/// Blank, oversized, or path-unsafe table/metric name rejected before Gauge
/// permission checks or explore queries.
///
/// Callers map this into Leptos `ServerFnError` (or equivalent) at the `#[server]`
/// boundary; the Display text stays stable for UI and contract tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SpectraQueryNameError {
    /// Table or metric name was empty or whitespace-only.
    EmptyTableName,
    /// Table or metric name exceeded [`MAX_SPECTRA_QUERY_NAME_CHARS`].
    TableNameTooLong,
    /// Table or metric name contained `/`, `\`, ASCII controls, or was `.` / `..`.
    UnsafeTableName,
}

impl std::fmt::Display for SpectraQueryNameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyTableName => write!(f, "Spectra query table name is required"),
            Self::TableNameTooLong => write!(
                f,
                "Spectra query table name exceeds {MAX_SPECTRA_QUERY_NAME_CHARS} characters"
            ),
            Self::UnsafeTableName => write!(
                f,
                "Spectra query table name contains unsafe path characters"
            ),
        }
    }
}

impl std::error::Error for SpectraQueryNameError {}

/// ASCII controls (C0 + DEL) plus path separators. Avoids `char::is_control`,
/// which is not `const` on the leptos-lints pinned nightly.
const fn is_unsafe_ops_id_char(c: char) -> bool {
    c <= '\u{1f}' || c == '\u{7f}' || c == '/' || c == '\\'
}

/// Rejects blank, oversized, path-separating, control, or `.` / `..` table/metric
/// names before host permission checks run.
///
/// Dotted names such as `ops.events` remain valid; only the exact segments `.`
/// and `..` are rejected.
///
/// # Errors
///
/// Returns a [`SpectraQueryNameError`] variant when `table` is empty/whitespace-only,
/// longer than [`MAX_SPECTRA_QUERY_NAME_CHARS`], contains `/` `\` or ASCII controls,
/// or is exactly `.` / `..`.
pub fn validate_spectra_query_name(table: &str) -> Result<(), SpectraQueryNameError> {
    let trimmed = table.trim();
    if trimmed.is_empty() {
        return Err(SpectraQueryNameError::EmptyTableName);
    }
    if trimmed.chars().count() > MAX_SPECTRA_QUERY_NAME_CHARS {
        return Err(SpectraQueryNameError::TableNameTooLong);
    }
    if trimmed == "." || trimmed == ".." {
        return Err(SpectraQueryNameError::UnsafeTableName);
    }
    if trimmed.chars().any(is_unsafe_ops_id_char) {
        return Err(SpectraQueryNameError::UnsafeTableName);
    }
    Ok(())
}

/// Gauge permission name for querying a Spectra table or metric.
#[must_use]
pub fn spectra_query_permission_name(table: &str) -> String {
    format!("spectra.query.{}", table.trim())
}

const HEX: &[u8; 16] = b"0123456789ABCDEF";

/// Percent-encode a single path segment for `/spectra/...` hrefs.
///
/// Leaves RFC 3986 unreserved characters alone (`ALPHA` / `DIGIT` / `-` `.` `_`
/// `~`). Encodes `/`, `\`, controls, spaces, and other bytes so raw `format!`
/// hrefs cannot smuggle extra path segments.
#[must_use]
pub fn encode_ops_path_segment(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for &b in raw.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push('%');
                out.push(HEX[(b >> 4) as usize] as char);
                out.push(HEX[(b & 0x0f) as usize] as char);
            }
        }
    }
    out
}

/// `/spectra/schema/{encoded}` detail href.
#[must_use]
pub fn spectra_schema_path(name: &str) -> String {
    format!("/spectra/schema/{}", encode_ops_path_segment(name))
}

/// `/spectra/schema/{encoded}/explore` event explore href.
#[must_use]
pub fn spectra_schema_explore_path(name: &str) -> String {
    format!("/spectra/schema/{}/explore", encode_ops_path_segment(name))
}

/// `/spectra/metric/{encoded}/explore` metric explore href.
#[must_use]
pub fn spectra_metric_explore_path(name: &str) -> String {
    format!("/spectra/metric/{}/explore", encode_ops_path_segment(name))
}

/// Catalog listing used by `list_schema_metadata` after request context resolves.
#[must_use]
pub fn schema_metadata_list() -> Vec<SchemaListItem> {
    list_schemas()
}

/// Schema detail used by `get_schema_metadata` after request context resolves.
#[must_use]
pub fn schema_metadata_detail(name: &str) -> Option<SchemaDetailDto> {
    schema_detail(name)
}

/// Empty metrics result with no series or headline values.
#[must_use]
pub const fn empty_metrics_query_result() -> MetricsQueryResult {
    MetricsQueryResult {
        series: Vec::new(),
        headline: Vec::new(),
    }
}

/// Empty event-log payload for a table (unknown schema → default `ts` column).
#[must_use]
pub fn empty_event_query_result(table: &str) -> EventQueryResult {
    rows_to_event_result(table, Vec::new(), 0)
}

/// Empty time-series aggregate result with no series or headline values.
#[must_use]
pub const fn empty_event_aggregate_result() -> EventAggregateResult {
    EventAggregateResult::TimeSeries {
        series: Vec::new(),
        headline: Vec::new(),
    }
}

#[cfg(test)]
mod unit_tests;

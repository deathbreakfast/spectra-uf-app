#![recursion_limit = "256"]
//! Spectra operations app — browse registered schemas and explore event logs and metrics.
//!
//! Leptos UI mounted under `/spectra` so operators can inspect schema metadata and run
//! explore queries without building custom pages. Registers alongside other product apps via
//! `uf_app!` and requires an authenticated session with `QueryTable` before server functions
//! load catalog or explore data.
//!
//! Orbital inventory macros (`uf_app!`, `orbital_routes_extract`) emit undocumented
//! associated items, so this crate allows `missing_docs` at the crate root while keeping
//! hand-written modules and items documented.
//!
//! ## Features
//!
//! - **Spectra admin routes** — Nested `/spectra` route tree behind auth for schema home,
//!   index, detail, and explore pages. Mount once when the host router starts.
//!   [Get started](#mount-spectra-routes)
//! - **Schema catalog** — [`SchemaIndexPage`] and [`SchemaDetailPage`] list and inspect
//!   registered schemas via [`list_schema_metadata`] and [`get_schema_metadata`].
//!   [Get started](#browse-schemas)
//! - **Event explore** — [`EventExplorePage`] loads paginated event rows and chart
//!   aggregates via [`query_events`] and [`query_event_aggregate`].
//!   [Get started](#explore-events)
//! - **Metric explore** — [`MetricExplorePage`] loads time-series and headline stats via
//!   [`query_metrics`]. [Get started](#explore-metrics)
//! - **Dashboards** — [`DashboardIndexPage`] lists saved dashboards (yours, shared with you,
//!   and the built-ins) and [`DashboardDetailPage`] shows one: a toolbar for range, variables
//!   and filters, collapsible sections, and chart, table and text panels. Panels the viewer
//!   can't query show locked and never fetch; personal fields are masked.
//!   [`server::get_dashboard_view`] and [`server::query_dashboard_panel`] load them.
//!   Owners and editors change one on [`DashboardEditPage`]: a twelve-column grid with drag,
//!   resize and keyboard moves, sections, text panels and variables, saved with
//!   [`server::save_dashboard`] against the version the edit started from.
//! - **Callsite graph** — [`CallsiteGraphPage`] links the source lines that wrote event rows
//!   and metric points to the tables and metrics they wrote, via [`get_callsite_graph`]. [Get started](#trace-emit-sites)
//! - **Server function wrappers** — [`mod@server`] Higgs `#[server]` fns, per-table Gauge
//!   checks via [`require_spectra_query`], and re-exports of [`spectra_backend`] helpers.
//! - **Permission manifest** — [`SpectraPermission`] and [`SPECTRA_QUERY_PERMISSION`] for
//!   host manifest wiring.
//! - **Help spotlight tours** — Route-scoped ELI5 tours via [`mod@help_steps`]. Call
//!   [`ensure_help_steps_linked`] so inventory links into the host; enable
//!   `uf-integrations` `offering-help` (or `full`) so `HelpTourPlayer` mounts.
//!   [Get started](#link-spectra-spotlight-tours)
//!
//! ## Mount Spectra routes
//!
//! [`SpectraRoutes`] nests the full `/spectra` subtree inside a host Leptos `<Routes>` tree.
//! Operators get schema catalog pages and event/metric explore views. Mount during host router
//! setup at startup, alongside other `uf_app!` product routes — the macro registers launcher
//! metadata and the `/spectra` inventory entry.
//!
//! **Prerequisites:** `ssr` on this crate; authenticated session; `QueryTable` permission
//! ([`SPECTRA_QUERY_PERMISSION`]); host-injected Spectra query backend for live explore data.
//!
//! ```rust,ignore
//! use leptos::prelude::*;
//! use leptos_router::components::Routes;
//! use spectra_app::SpectraRoutes;
//!
//! view! {
//!     <Routes fallback=|| "not found">
//!         <SpectraRoutes />
//!     </Routes>
//! }
//! ```
//!
//! On success `/spectra` resolves to the schema home, `/spectra/schema` lists registered
//! schemas, and nested detail and explore routes load per-schema pages. Unauthenticated
//! sessions are rejected by server functions — see root `SECURITY.md`.
//!
//! ## Browse schemas
//!
//! Schema pages list every registered Spectra schema and show field metadata on detail.
//! [`SchemaIndexPage`] and [`SpectraHomePage`] call [`list_schema_metadata`] for the index;
//! [`SchemaDetailPage`] calls [`get_schema_metadata`] for one schema name. Detail renders
//! [`spectra_core::SchemaFieldDto`] rows (name, rust type, classification) in a Fields table —
//! empty `fields` shows an empty state instead of inventing rows. Open these routes when
//! operators need column types, partition hints, or quick links into explore views.
//!
//! **Prerequisites:** [`SpectraRoutes`] mounted; `ssr` feature; `QueryTable` permission;
//! schema names must pass `spectra_backend::validate_spectra_query_name` on detail lookup.
//!
//! ```rust,ignore
//! use spectra_app::{list_schema_metadata, get_schema_metadata, SchemaIndexPage, SchemaDetailPage};
//! use spectra_core::{SchemaFieldDto, SchemaListItem};
//!
//! let _index: SchemaIndexPage;
//! let _detail: SchemaDetailPage;
//! let schemas: Vec<SchemaListItem> = list_schema_metadata().await?;
//! let schema_name = schemas.first().map(|s| s.table_or_metric.as_str());
//! assert_eq!(schema_name, Some("ops.events"));
//!
//! let detail = get_schema_metadata("ops.events".into()).await?;
//! assert_eq!(detail.as_ref().map(|d| d.table_or_metric.as_str()), Some("ops.events"));
//! let fields: &[SchemaFieldDto] = detail.as_ref().map(|d| d.fields.as_slice()).unwrap_or(&[]);
//! assert!(fields.iter().any(|f| f.name == "message") || fields.is_empty());
//! ```
//!
//! On success the index returns sorted [`spectra_core::SchemaListItem`] rows and detail resolves one schema
//! or returns `None` when the name is unknown. Blank or path-unsafe names fail validation
//! before catalog lookup.
//!
//! ## Explore events
//!
//! [`EventExplorePage`] puts one toolbar across the top: the window (a preset that ends now,
//! or a custom range), view tabs (Rows, Time series, Bar, Pie, Table), the controls the
//! view uses (Measure, Bucket, Group by) and the filters as tags with **Add filter**. Every
//! change applies at once and rewrites the URL, so the address is always a link to the view.
//! Rows come from [`query_events`]; chart views call [`query_event_aggregate`] and draw the
//! chart without the grid. Use this route when operators audit recent rows or bucketed
//! counts for a schema-backed event table.
//!
//! Add filter offers comparisons that fit the field's type, from [`get_explore_fields`].
//! Personal fields show as `***`, filter only on whether they're set (the server refuses a
//! value filter on one), and a chart grouped by one shows stand-in labels such as
//! "Customer 1" in place of the stored values.
//!
//! Rows page on the server, 50 at a time. Sort and the explorer's filters go into each page
//! request, and the footer total is the backend's count of matching rows. The grid keeps
//! Columns and Export. The home dashboard's 24h tile sums that count over every registered
//! event table the operator may query.
//!
//! **Prerequisites:** Routes mounted; `QueryTable` plus per-table Gauge `spectra.query.{table}`
//! via [`require_spectra_query`]; table names must pass `spectra_backend::validate_spectra_query_name`.
//!
//! ```rust,ignore
//! use chrono::Utc;
//! use spectra_app::{query_events, query_event_aggregate, EventExplorePage};
//! use spectra_core::{EventExploreView, EventQuery, EventAggregateRequest, GridPaginationModel};
//!
//! let _page: EventExplorePage;
//! let view = EventExploreView::EventLog;
//! assert_eq!(view, EventExploreView::EventLog);
//!
//! let query = EventQuery {
//!     table: "ops.events".into(),
//!     start: Utc::now() - chrono::Duration::hours(24),
//!     end: Utc::now(),
//!     partition: None,
//!     pagination: GridPaginationModel::default(),
//!     sort: vec![],
//!     filter: Default::default(),
//! };
//! let rows = query_events(query).await?;
//! // `row_count` is the total matching rows across pages, not this page's length.
//! let _total = rows.row_count;
//!
//! let agg = EventAggregateRequest {
//!     table: "ops.events".into(),
//!     start: Utc::now() - chrono::Duration::hours(24),
//!     end: Utc::now(),
//!     aggregation: Default::default(),
//!     view: Default::default(),
//! };
//! let chart = query_event_aggregate(agg).await?;
//! assert!(matches!(chart, spectra_core::EventAggregateResult::TimeSeries { .. }));
//! ```
//!
//! On success `rows` carries column definitions and a page of grid rows from the host's Spectra
//! router; chart queries return an aggregate payload shape the Orbital charts
//! can render. Denied Gauge permissions surface as `ServerFnError` before the query runs.
//!
//! ## Explore metrics
//!
//! Metric explore pages chart time-series and headline stats for one metric family.
//! [`MetricExplorePage`] calls [`query_metrics`] with a [`spectra_core::MetricsQuery`] describing the
//! metric name, time range, and label matchers. The toolbar keeps time-range presets beside a
//! Refresh Data control that re-runs the same query without navigating away. Open this route when
//! operators inspect throughput, latency, or custom counters registered in Spectra.
//!
//! **Prerequisites:** Routes mounted; `QueryTable` plus per-metric Gauge `spectra.query.{metric}`
//! via [`require_spectra_query`]; metric names must pass `spectra_backend::validate_spectra_query_name`.
//!
//! ```rust,ignore
//! use chrono::Utc;
//! use spectra_app::{query_metrics, MetricExplorePage};
//! use spectra_core::MetricsQuery;
//!
//! let _page: MetricExplorePage;
//! let query = MetricsQuery {
//!     metric: "ops.request.duration".into(),
//!     start: Utc::now() - chrono::Duration::hours(1),
//!     end: Utc::now(),
//!     step_secs: Some(60),
//!     label_matchers: vec![],
//! };
//! let result = query_metrics(query).await?;
//! assert_eq!(result.series.len(), 0);
//! ```
//!
//! On success `result` carries `series` and `headline` vectors from the host's Spectra
//! router (empty when no points match). Oversized or path-unsafe metric names are rejected before permission
//! checks.
//!
//! ## Feature flags
//!
//! | Flag | Effect |
//! |------|--------|
//! | `ssr` | Server-side Leptos split; required for `#[server]` fns and Higgs/Gauge IO. |
//! | `hydrate` | Client-side hydration for routed pages and Orbital shell components. |
//!
//! ## Routes
//!
//! Mounted under `/spectra` by [`SpectraRoutes`]. Every server fn requires an authenticated
//! session and [`SPECTRA_QUERY_PERMISSION`]. Explore queries additionally call
//! [`server::require_spectra_query`] for Gauge `spectra.query.{table}` before the
//! query backend (the host's Spectra router) runs.
//!
//! | Path | Page | Key server fn(s) |
//! |---|---|---|
//! | `/spectra` | [`SpectraHomePage`] | [`list_schema_metadata`] |
//! | `/spectra/dashboards` | [`DashboardIndexPage`] | [`server::list_dashboards`] |
//! | `/spectra/dashboards/:id` | [`DashboardDetailPage`] | [`server::get_dashboard_view`], [`server::query_dashboard_panel`] |
//! | `/spectra/dashboards/:id/edit` | [`DashboardEditPage`] | [`server::get_dashboard_view`], [`server::save_dashboard`], [`server::list_versions`] |
//! | `/spectra/schema` | [`SchemaIndexPage`] | [`list_schema_metadata`] |
//! | `/spectra/schema/:name` | [`SchemaDetailPage`] | [`get_schema_metadata`] |
//! | `/spectra/schema/:name/explore` | [`EventExplorePage`] | [`query_events`], [`query_event_aggregate`], [`get_explore_fields`] |
//! | `/spectra/metric/:name/explore` | [`MetricExplorePage`] | [`query_metrics`] |
//!
//! ## Examples
//!
//! Start with [Mount Spectra routes](#mount-spectra-routes). The `spectra-backend` unit and integ
//! suites in `docs/VERIFICATION.md` cover server-fn contracts. Runnable host:
//! `examples/protected-spectra-host` (deny/allow + schema index; inventory `spectra` / `/spectra`).
//!
//! ## Link Spectra spotlight tours
//!
//! [`ensure_help_steps_linked`] force-links `#[help_spotlight_step]` inventory into the
//! host binary. Call it when mounting [`SpectraRoutes`] (already done inside
//! [`SpectraRoutes`]) or from the host boot path. Enable `uf-integrations`
//! `offering-help` (or `full`) so `HelpTourPlayer` mounts.
//!
//! **Prerequisites:** `ssr` / `hydrate` features on this crate; host shell with Help
//! offering enabled.
//!
//! ```rust,ignore
//! use spectra_app::{ensure_help_steps_linked, SpectraRoutes};
//!
//! ensure_help_steps_linked();
//! // Mount <SpectraRoutes /> inside the host <Routes> tree.
//! ```
//!
//! On success, visiting `/spectra` (and other Spectra routes) auto-plays pending
//! spotlight steps unless the operator already finished them. Missing
//! `offering-help` leaves the player unmounted — no tour, no panic.
//!
//! ## Trace emit sites
//!
//! Spectra stamps each event row and each metric point from a generated `*Recorder` with the
//! `file`, `line` and module of the call that wrote it. [`CallsiteGraphPage`] at `/spectra/graph`
//! folds the newest rows of every event table and the points of every metric the operator may
//! query into one node per `file:line`, with an arrow to the table it writes (yellow) or the
//! metric it records (blue), a row or point count per node, and a full list below. A 1h, 6h,
//! 24h, or 7d window sets how far back the scan reaches, and Show narrows the graph to tables or
//! metrics. Open this route to find which code path is filling a table or moving a metric.
//!
//! **Prerequisites:** Routes mounted; `QueryTable`; per-table Gauge `spectra.query.{table}` for
//! each table or metric that should appear. Rows with no callsite are counted in a notice, not
//! drawn; metric points without one (gauges, direct `try_record_*` calls) are skipped. Each table
//! contributes at most its newest 1000 rows, and the page says when a table had more.
//!
//! ```rust,ignore
//! use spectra_app::{get_callsite_graph, CallsiteGraphPage};
//!
//! let _page: CallsiteGraphPage;
//! let graph = get_callsite_graph(24).await?;
//! for site in &graph.sites {
//!     println!("{}:{} wrote {} to {}", site.file, site.line, site.count, site.target);
//! }
//! ```
//!
//! On success `sites` is sorted by file, line, kind, then target; `tables` and `metrics` list
//! each target that has at least one site, and `hidden_tables` names the tables the caller
//! can't query. An empty graph says why in `empty`: no backend, no grants, or nothing logged.
//!
//! ## Where to look next
//!
//! - [`SpectraLayout`] — shared app bar / nav shell wrapping every route.
//! - [`mod@help_steps`] — Help spotlight tour inventory; call [`ensure_help_steps_linked`].
//! - [`mod@server`] — server functions backing the UI, including [`require_spectra_query`].
//! - [`SpectraPermission`] / [`SPECTRA_QUERY_PERMISSION`] — permission enum and `QueryTable` name.
//! - `spectra_backend` — name validation, catalog helpers, and explore queries and empty-result fixtures.

// `#[component]` copies prop names into generated docs, `#[lazy_route]` emits `_this`, and Leptos
// props are owned by convention; `view!` bodies run long.
#![allow(
    clippy::doc_markdown,
    clippy::used_underscore_binding,
    clippy::needless_pass_by_value,
    clippy::too_many_lines
)]
#![allow(missing_docs)] // uf_app! / orbital_routes_extract emit undocumented associated items.
#![cfg_attr(
    any(feature = "ssr", feature = "hydrate"),
    allow(
        dead_code,
        unused_imports,
        unused_variables,
        unknown_lints
    ) // Server fn stubs and cfg(ssr) bodies leave the other feature's imports unused.
)]
use leptos::prelude::*;
use leptos_router::{
    components::{ParentRoute, Route},
    path, Lazy,
};
use uf_product_macros::uf_app;

mod components;
mod explore_time;
pub mod help_steps;
mod layout;
mod lazy_routes;
pub mod pages;
mod permissions;
pub mod server;

pub use help_steps::ensure_help_steps_linked;
pub use permissions::SpectraPermission;

pub use layout::SpectraLayout;
pub use lazy_routes::{
    prefetch_family, CallsiteGraphRoute, DashboardDetailRoute, DashboardEditRoute,
    DashboardIndexRoute, EventExploreRoute, MetricExploreRoute, SchemaDetailRoute,
    SchemaIndexRoute, SpectraHomeRoute, SpectraLayoutRouteView,
};
pub use pages::{
    CallsiteGraphPage, DashboardDetailPage, DashboardEditPage, DashboardIndexPage,
    EventExplorePage, MetricExplorePage, SchemaDetailPage, SchemaIndexPage, SpectraHomePage,
};
#[cfg(feature = "ssr")]
pub use server::ensure_table_query_permissions;
pub use server::{
    get_callsite_graph, get_explore_fields, get_schema_metadata, get_spectra_dashboard_summary,
    list_schema_metadata, query_event_aggregate, query_events, query_metrics,
    require_spectra_query, server_fn_is_permission_denied, SpectraDashboardSummary,
    SPECTRA_QUERY_PERMISSION,
};

uf_app! {
    name: "Spectra",
    id: "spectra",
    description: "Log and metric explorer",
    icon: "📊",
    version: "0.1.0",
    routes: SpectraRoutes,
    route_path: "/spectra",
    repository: "https://github.com/unified-field-dev/spectra-uf-app",
    permission_manifest: permissions::SpectraPermission,
}

/// Spectra's nested route tree, gated behind an auth guard and mounted at `/spectra`.
///
/// Leaf pages are [`LazyRoute`](leptos_router::LazyRoute) views so
/// `cargo leptos --split` can emit a separate WASM chunk for this family.
/// Registers the home, schema index/detail, and event/metric explore routes. Intended to be
/// used inside a host `<Routes>` component, e.g. `<SpectraRoutes />`.
///
/// Hosts should call [`ensure_table_query_permissions`] during SSR boot (after
/// Spectra schemas are registered) so Gauge has `spectra.query.*` rows for
/// Request Permission flows. Route mount alone does not create those rows.
#[allow(missing_docs)]
#[orbital_macros::orbital_routes_extract]
#[component(transparent)]
pub fn SpectraRoutes() -> impl leptos_router::MatchNestedRoutes + Clone {
    crate::help_steps::ensure_help_steps_linked();
    // Per-table Gauge permissions: hosts call `ensure_table_query_permissions(&admin_valence)`
    // at SSR boot after schema registration (see that fn's docs). Not invoked here —
    // route components have no Valence.
    view! {
        <ParentRoute path=path!("spectra") view=SpectraLayoutRouteView>
            <Route path=path!("") view={Lazy::<SpectraHomeRoute>::new()} />
            <Route path=path!("dashboards") view={Lazy::<DashboardIndexRoute>::new()} />
            <Route path=path!("dashboards/:id") view={Lazy::<DashboardDetailRoute>::new()} />
            <Route path=path!("dashboards/:id/edit") view={Lazy::<DashboardEditRoute>::new()} />
            <Route path=path!("schema") view={Lazy::<SchemaIndexRoute>::new()} />
            <Route path=path!("graph") view={Lazy::<CallsiteGraphRoute>::new()} />
            <Route path=path!("schema/:name") view={Lazy::<SchemaDetailRoute>::new()} />
            <Route path=path!("metric/:name/explore") view={Lazy::<MetricExploreRoute>::new()} />
            <Route path=path!("schema/:name/explore") view={Lazy::<EventExploreRoute>::new()} />
        </ParentRoute>
    }
    .into_inner()
}

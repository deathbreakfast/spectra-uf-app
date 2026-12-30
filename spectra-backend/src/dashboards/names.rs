//! Display names for dashboard owners and the people and groups they share with (`ssr`).
//!
//! Every lookup runs as the caller's own [`Valence`], so a name shows only where Lepton and
//! Gauge already let the caller read it. Anyone the caller can't read keeps their id (see
//! [`super::display_name`]).

use std::collections::{BTreeMap, BTreeSet};

use futures::future::join_all;
use valence::{Model, Valence};

use super::model::Principal;

/// Display names for `principals`, by [`Principal::key`], looked up at the same time.
///
/// A person reads as Gauge's picker label, their profile name and a short id. A group reads
/// as its Gauge name. Duplicates are looked up once; anyone whose lookup fails or finds
/// nothing is left out.
pub async fn principal_names<'a>(
    v: &Valence,
    principals: impl IntoIterator<Item = &'a Principal>,
) -> BTreeMap<String, String> {
    let distinct: BTreeSet<&Principal> = principals.into_iter().collect();
    join_all(distinct.into_iter().map(|p| async move {
        let name = match p {
            Principal::User(id) => user_name(v, id).await,
            Principal::Group(id) => group_name(v, id).await,
        };
        name.map(|name| (p.key(), name))
    }))
    .await
    .into_iter()
    .flatten()
    .collect()
}

async fn user_name(v: &Valence, id: &str) -> Option<String> {
    match lepton_identity::generated::User::get(id, v, valence::use_!(r"On the **Spectra dashboards** list and on a dashboard, we **load the owner and the people it's shared with** so they show by name instead of by id. Only people who can open the dashboard see the names.")).await {
        Ok(Some(user)) => Some(gauge::search_sources::user_principal_label(&user, id, v).await),
        Ok(None) => None,
        Err(err) => {
            log::debug!("Spectra dashboards: no name for user {id}: {err}");
            None
        }
    }
}

async fn group_name(v: &Valence, id: &str) -> Option<String> {
    match gauge::service::get_group_detail(id, v).await {
        Ok(Some(group)) => Some(group.name),
        Ok(None) => None,
        Err(err) => {
            log::debug!("Spectra dashboards: no name for group {id}: {err}");
            None
        }
    }
}

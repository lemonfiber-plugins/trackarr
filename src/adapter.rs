//! What this adapter says it is, and the kit that serves its contracts.

use std::sync::Arc;

use lemonfiber_adapter_kit::{Kit, Readiness};
use lemonfiber_contract::adapter::{About, Release};
use lemonfiber_contract::capabilities::{indexer, owner};

use crate::trackarr::Trackarr;

/// Where Trackarr's application answers, by its service id and the port it listens on.
pub const ADDRESS: &str = "http://trackarr:3000";

/// The upstream this adapter fronts, as its project names itself.
pub const UPSTREAM: &str = "Trackarr";

include!(concat!(env!("OUT_DIR"), "/fronted.rs"));

/// What this adapter says it is: the contracts it speaks and the release it supports.
#[must_use]
pub fn about() -> About {
    About {
        speaks: vec![
            lemonfiber_contract::spoken(owner::claim::CAPABILITY, owner::claim::MAJOR),
            lemonfiber_contract::spoken(indexer::source::CAPABILITY, indexer::source::MAJOR),
        ],
        upstream: UPSTREAM.to_owned(),
        releases: vec![Release {
            version: RELEASE.to_owned(),
            digest: DIGEST.to_owned(),
        }],
    }
}

/// The contracts, served from `trackarr` under `key`, ready while Trackarr answers.
#[must_use]
pub fn kit(key: String, trackarr: Arc<Trackarr>) -> Kit {
    let asked = Arc::clone(&trackarr);
    let ready: Readiness = Arc::new(move || {
        let asked = Arc::clone(&asked);
        Box::pin(async move { asked.answers().await })
    });
    Kit::new(key, about())
        .ready_when(ready)
        .serving(owner::claim::served(Arc::clone(&trackarr)))
        .serving(indexer::source::served(trackarr))
}

#[cfg(test)]
mod tests;

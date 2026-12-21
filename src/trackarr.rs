//! Trackarr as an indexer source. Its application serves the Torznab API, which answers a
//! search under a key a Trackarr account holds and its capabilities to anybody. The key the
//! adapter hands on is the one the operator copied from Trackarr's Integrations page; the
//! release is the one the application's own page carries.

pub mod caps;

#[cfg(test)]
pub(crate) mod testing;

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use lemonfiber_adapter_kit::credential::Holding;
use lemonfiber_ports::http::{Http, Method, Request, Response};
use lemonfiber_ports::service::{Failure, Identity, Sourcing, TorznabApi};
use serde::Deserialize;

/// What a failure names Trackarr as.
pub const SERVICE: &str = "trackarr-app";

/// The name Trackarr gives itself.
pub const NAME: &str = "Trackarr";

/// The field of `upstream.json` holding the operator's key.
pub const KEY: &str = "key";

/// Where Trackarr answers whether it and the database and cache it keeps its state in
/// are up.
const HEALTH: &str = "/api/health";

/// What Trackarr answers there while all three are.
const UP: &str = "healthy";

/// The page Trackarr serves a caller presenting nothing, before its first account is made
/// and after; until then every other page sends that caller here. Its runtime settings
/// carry Trackarr's release.
const PAGE: &str = "/auth/register";

/// The runtime setting naming Trackarr's release.
const RELEASE: &str = "appVersion";

/// The Torznab API Trackarr serves, as a Torznab client is pointed at it.
pub const TORZNAB: &str = "/api/torznab";

/// Where that API answers, beneath it, as a Torznab client asks it.
const API: &str = "/api";

/// How long Trackarr is waited for.
const PATIENCE: Duration = Duration::from_secs(10);

/// Why Trackarr's Torznab API is not handed on while it names no category.
pub const NO_CATEGORY: &str =
    "Trackarr's Torznab API names no category, so it serves nothing to search";

/// What Trackarr answers on its health path.
#[derive(Deserialize)]
struct Health {
    status: String,
}

/// Trackarr, as the adapter reaches it.
pub struct Trackarr {
    http: Arc<dyn Http>,
    at: String,
    key: Arc<dyn Holding>,
}

impl Trackarr {
    /// Trackarr at `at`, asked through `http`, searched with the key `key` holds.
    #[must_use]
    pub fn new(http: Arc<dyn Http>, at: String, key: Arc<dyn Holding>) -> Self {
        Self { http, at, key }
    }

    /// Whether Trackarr answers that it, its database and its cache are up.
    pub async fn answers(&self) -> bool {
        let Ok(answer) = self.sent(HEALTH).await else {
            return false;
        };
        answer.status == 200
            && serde_json::from_str::<Health>(&answer.body).is_ok_and(|said| said.status == UP)
    }

    /// Ask Trackarr `GET` at `path`; unavailable where nothing answered.
    async fn sent(&self, path: &str) -> Result<Response, Failure> {
        self.http
            .send(&Request {
                method: Method::Get,
                url: format!("{}{path}", self.at),
                headers: Vec::new(),
                body: None,
                pinned: None,
                deadline: Some(PATIENCE),
            })
            .await
            .map_err(|_| unavailable())
    }
}

#[async_trait]
impl Sourcing for Trackarr {
    async fn identity(&self) -> Result<Identity, Failure> {
        let answer = self.sent(PAGE).await?;
        if answer.status != 200 {
            return Err(refused(&format!(
                "Trackarr answered {} for its page",
                answer.status
            )));
        }
        let version =
            release_in(&answer.body).ok_or_else(|| refused("Trackarr's page names no release"))?;
        Ok(Identity {
            name: NAME.to_owned(),
            version,
        })
    }

    async fn torznab(&self) -> Result<TorznabApi, Failure> {
        let api_key = self.key.key().map_err(|why| refused(&why))?;
        let answer = self.sent(&format!("{TORZNAB}{API}?t=caps")).await?;
        if answer.status != 200 {
            return Err(refused(&format!(
                "Trackarr answered {} for its Torznab capabilities",
                answer.status
            )));
        }
        let categories = caps::categories(&answer.body).map_err(|why| refused(&why))?;
        if categories.is_empty() {
            return Err(refused(NO_CATEGORY));
        }
        Ok(TorznabApi {
            url: format!("{}{TORZNAB}", self.at),
            api_key,
            categories,
        })
    }
}

/// The release the runtime settings on Trackarr's page name: the string after
/// `appVersion`, written with its name quoted or bare.
fn release_in(page: &str) -> Option<String> {
    [format!("\"{RELEASE}\":\""), format!("{RELEASE}:\"")]
        .iter()
        .find_map(|named| page.split_once(named.as_str()))
        .and_then(|(_, after)| after.split_once('"'))
        .map(|(release, _)| release)
        .filter(|release| {
            !release.is_empty()
                && release
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b".-+".contains(&byte))
        })
        .map(str::to_owned)
}

/// A refusal saying `detail`.
fn refused(detail: &str) -> Failure {
    Failure::Refused {
        service: SERVICE.to_owned(),
        detail: detail.to_owned(),
    }
}

/// Trackarr not answering.
fn unavailable() -> Failure {
    Failure::Unavailable {
        service: SERVICE.to_owned(),
    }
}

#[cfg(test)]
mod tests;

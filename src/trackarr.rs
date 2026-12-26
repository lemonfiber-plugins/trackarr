//! Trackarr as an indexer source whose administrator lemonfiber claims. Its application
//! serves the Torznab API, which answers a search under a key a Trackarr account holds and
//! its capabilities to anybody. The key the adapter hands on is the one Trackarr holds for
//! the administrator lemonfiber registered, read signed in as it; the release is the one
//! the application's own page carries.

pub mod caps;
pub mod deriving;
mod keeping;
pub mod known;
pub mod owning;
pub mod signing;
pub mod telling;

#[cfg(test)]
mod secrecy;
#[cfg(test)]
pub(crate) mod testing;

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use lemonfiber_adapter_kit::credential::Holding;
use lemonfiber_adapter_kit::endpoint::Endpoint;
use lemonfiber_ports::http::{Http, Method, Request, Response, JSON};
use lemonfiber_ports::service::{Failure, Identity, Sourcing, TorznabApi};
use serde::Deserialize;
use tokio::sync::{Mutex, MutexGuard};

use self::keeping::Kept;
use self::known::Known;
use self::telling::Telling;

/// What a failure names Trackarr as.
pub const SERVICE: &str = "trackarr";

/// The name Trackarr gives itself.
pub const NAME: &str = "Trackarr";

/// The name of the administrator lemonfiber registers on Trackarr.
pub const ADMINISTRATOR: &str = "lemonfiber";

/// The field of `upstream.json` holding the password of the administrator lemonfiber minted.
pub const PASSWORD: &str = "password";

/// The field of `upstream.json` holding the panic password lemonfiber minted, which
/// Trackarr's first account is registered with.
pub const PANIC: &str = "panic";

/// What Trackarr's Torznab keys begin with (`server/utils/apiKey.ts`).
const KEY_PREFIX: &str = "tk_";

/// How many hexadecimal characters follow [`KEY_PREFIX`] in a Torznab key Trackarr makes.
const KEY_HEX: usize = 40;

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
    endpoint: Endpoint,
    password: Arc<dyn Holding>,
    panic: Arc<dyn Holding>,
    known: Known,
    told: Arc<dyn Telling>,
    kept: Mutex<Kept>,
}

impl Trackarr {
    /// Trackarr at `at`, asked through `http`, claimed with the password `password` holds
    /// and the panic password `panic` holds, signed in to presenting the mark `known` keeps,
    /// telling `told` what fails beside an answer.
    #[must_use]
    pub fn new(
        http: Arc<dyn Http>,
        at: String,
        password: Arc<dyn Holding>,
        panic: Arc<dyn Holding>,
        known: Known,
        told: Arc<dyn Telling>,
    ) -> Self {
        Self {
            endpoint: Endpoint::new(http, at, SERVICE),
            password,
            panic,
            known,
            told,
            kept: Mutex::new(Kept::default()),
        }
    }

    /// What is kept of the last sign-in under the password held now, held until it is
    /// dropped, so questions asked at once share one sign-in.
    async fn kept(&self) -> MutexGuard<'_, Kept> {
        let mut kept = self.kept.lock().await;
        kept.under(self.password.key().ok());
        kept
    }

    /// Whether Trackarr answers that it, its database and its cache are up.
    pub async fn answers(&self) -> bool {
        let Ok(answer) = self.sent(Method::Get, HEALTH, None).await else {
            return false;
        };
        answer.status == 200
            && serde_json::from_str::<Health>(&answer.body).is_ok_and(|said| said.status == UP)
    }

    /// Ask Trackarr `method` at `path`, sending `body` as JSON where there is one;
    /// unavailable where nothing answered.
    async fn sent(
        &self,
        method: Method,
        path: &str,
        body: Option<String>,
    ) -> Result<Response, Failure> {
        self.asked(method, path, body, None).await
    }

    /// Ask Trackarr `method` at `path`, sending `body` as JSON where there is one and
    /// carrying `cookies` where there are some; unavailable where nothing answered.
    async fn asked(
        &self,
        method: Method,
        path: &str,
        body: Option<String>,
        cookies: Option<&str>,
    ) -> Result<Response, Failure> {
        let typed = body
            .as_ref()
            .map(|_| ("content-type".to_owned(), JSON.to_owned()));
        let carried = cookies.map(|cookies| ("cookie".to_owned(), cookies.to_owned()));
        let headers = typed.into_iter().chain(carried).collect();
        self.endpoint
            .send(&Request {
                method,
                url: self.endpoint.url(path),
                headers,
                body,
                pinned: None,
                deadline: Some(PATIENCE),
            })
            .await
    }
}

/// Whether `key` is spelled as a Torznab key Trackarr makes: [`KEY_PREFIX`] and
/// [`KEY_HEX`] lowercase hexadecimal characters.
fn keyed(key: &str) -> bool {
    key.strip_prefix(KEY_PREFIX).is_some_and(|hex| {
        hex.len() == KEY_HEX
            && hex
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    })
}

#[async_trait]
impl Sourcing for Trackarr {
    async fn identity(&self) -> Result<Identity, Failure> {
        let answer = self.sent(Method::Get, PAGE, None).await?;
        if answer.status != 200 {
            return Err(self
                .endpoint
                .refused(&format!("Trackarr answered {} for its page", answer.status)));
        }
        let version = release_in(&answer.body)
            .ok_or_else(|| self.endpoint.refused("Trackarr's page names no release"))?;
        Ok(Identity {
            name: NAME.to_owned(),
            version,
        })
    }

    async fn torznab(&self) -> Result<TorznabApi, Failure> {
        let api_key = self.administrators_key().await?;
        let answer = self
            .sent(Method::Get, &format!("{TORZNAB}{API}?t=caps"), None)
            .await?;
        if answer.status != 200 {
            return Err(self.endpoint.refused(&format!(
                "Trackarr answered {} for its Torznab capabilities",
                answer.status
            )));
        }
        let categories =
            caps::categories(&answer.body).map_err(|why| self.endpoint.refused(&why))?;
        if categories.is_empty() {
            return Err(self.endpoint.refused(NO_CATEGORY));
        }
        Ok(TorznabApi {
            url: self.endpoint.url(TORZNAB),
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

#[cfg(test)]
mod tests;

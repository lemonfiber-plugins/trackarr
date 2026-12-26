//! Signing in to Trackarr as the administrator lemonfiber minted, as Trackarr's sign-in page
//! does, and reading the Torznab key that administrator holds under the session it opens.
//!
//! Trackarr's sign-in takes no password: the page asks for the account's salt and a
//! single-use challenge, then sends the verifier the password amounts to under that salt
//! (`server/api/auth/challenge.get.ts`, `server/api/auth/login.post.ts`). Its session is a
//! cookie Trackarr marks `Secure`, which the adapter carries back itself, over HTTP on the
//! stack's network.
//!
//! Trackarr counts every sign-in it refuses against the name signed in to, and pauses that
//! name's sign-ins after enough of them. Asking for a salt is not counted. The salt it hands
//! out for a name is the one the account under it was registered with, or, for a name no
//! account holds, one it makes from the name under its own secret. The adapter registers
//! with a salt derived from the password, so it signs in only where Trackarr hands out that
//! salt, and sends no sign-in Trackarr would refuse against an account lemonfiber did not
//! register.
//!
//! Trackarr also takes only so many sign-ins from one address, so a session it still honours
//! is used again ([`super::keeping`]).

use lemonfiber_adapter_kit::endpoint::form_encoded;
use lemonfiber_ports::http::{Method, Response};
use lemonfiber_ports::service::Failure;
use serde::Deserialize;

use super::keeping::Kept;
use super::known::COOKIE;
use super::owning::Status;
use super::{deriving, Trackarr, ADMINISTRATOR};

/// Where Trackarr hands out an account's salt and a challenge to sign in with.
pub(super) const CHALLENGE: &str = "/api/auth/challenge";

/// Where Trackarr takes a sign-in.
pub(super) const LOGIN: &str = "/api/auth/login";

/// Where Trackarr answers the Torznab key of the account signed in, making one where it
/// holds none.
pub(super) const API_KEY: &str = "/api/auth/api-key";

/// What Trackarr says to a sign-in whose challenge it no longer holds.
const CHALLENGE_SPENT: &str = "Invalid or expired challenge";

/// Why nothing is signed in to where the salt and the verifier could not be worked out.
const UNWORKED: &str =
    "the salt and the verifier of the administrator's password could not be worked out";

/// What the adapter's log says where Trackarr's mark of a signed-in browser could not be
/// kept.
pub const UNKEPT: &str = "Trackarr's mark of a browser signed in as its administrator could not be kept in the adapter's configuration, so failed sign-ins others send under that name can pause the adapter's own";

/// Why no key is handed on while Trackarr's administrator is not lemonfiber's.
pub const NOT_OURS: &str =
    "Trackarr's administrator is not the one lemonfiber registered, so no key of it is handed on";

/// Why no key is handed on while Trackarr asks the administrator for a second factor.
pub const SECOND_FACTOR: &str =
    "Trackarr's administrator signs in with a second factor now, which the adapter does not hold, so its key cannot be read";

/// What a sign-in as the administrator lemonfiber minted came to.
#[derive(Clone, PartialEq, Eq)]
pub(super) enum SignedIn {
    /// Signed in: the cookies the session is carried in, and whether the account is
    /// Trackarr's administrator.
    Session {
        /// The cookies, as a `Cookie` header carries them.
        cookies: String,
        /// Whether the account is Trackarr's administrator.
        administrator: bool,
    },
    /// The password was proven and Trackarr asks for a second factor.
    SecondFactor,
    /// The account under the name was not registered with the password, so no sign-in was
    /// sent, or Trackarr refused the name and the password.
    Refused,
}

impl std::fmt::Debug for SignedIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Session { administrator, .. } => f
                .debug_struct("Session")
                .field("administrator", administrator)
                .finish_non_exhaustive(),
            Self::SecondFactor => f.write_str("SecondFactor"),
            Self::Refused => f.write_str("Refused"),
        }
    }
}

/// What Trackarr answers for a salt and a challenge.
#[derive(Deserialize)]
struct Challenge {
    salt: String,
    challenge: String,
}

/// The account a sign-in or a sign-up answers with.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Account {
    pub(super) is_admin: bool,
}

/// What a sign-in or a sign-up answers with.
#[derive(Deserialize)]
pub(super) struct Accepted {
    pub(super) user: Account,
}

/// What Trackarr answers a refused call with: its words, and what its page reads beside
/// them.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Refusal {
    message: String,
    data: Option<Beside>,
}

/// What a refused sign-in carries for Trackarr's page beside its words.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Beside {
    two_factor: Option<String>,
}

/// What Trackarr answers for the Torznab key.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Keyed {
    api_key: Option<String>,
}

impl Trackarr {
    /// The session `kept` where `status`, answered to it, names the account it is signed in
    /// as; a sign-in otherwise.
    pub(super) async fn resumed(
        &self,
        kept: &mut Kept,
        status: &Status,
    ) -> Result<SignedIn, Failure> {
        match (kept.session(), &status.user) {
            (Some(cookies), Some(user)) => Ok(SignedIn::Session {
                cookies: cookies.to_owned(),
                administrator: user.is_admin,
            }),
            _ => self.signed_in(kept).await,
        }
    }

    /// Sign in as the administrator lemonfiber minted, keeping the session it opens in
    /// `kept`, or read again the answer kept there while it stands.
    pub(super) async fn signed_in(&self, kept: &mut Kept) -> Result<SignedIn, Failure> {
        let password = self
            .password
            .key()
            .map_err(|why| self.endpoint.refused(&why))?;
        let asked = self
            .sent(
                Method::Get,
                &format!(
                    "{CHALLENGE}?{}",
                    form_encoded(&[("username", ADMINISTRATOR)])
                ),
                None,
            )
            .await?;
        let given: Challenge = self
            .endpoint
            .decode(&asked, "Trackarr's salt and challenge could not be read")?;
        let made = tokio::task::spawn_blocking(move || deriving::credentials(&password))
            .await
            .ok()
            .ok_or(self.endpoint.refused(UNWORKED))?;
        if given.salt != made.salt {
            return Ok(SignedIn::Refused);
        }
        if let Some(answer) = kept.unopened() {
            return self.unopened(answer);
        }
        kept.forget();
        let body = serde_json::json!({
            "username": ADMINISTRATOR,
            "challenge": given.challenge,
            "verifier": made.verifier,
        });
        let recalled = self.known.recalled().await;
        let presented = recalled.as_ref().map(|mark| format!("{COOKIE}={mark}"));
        let answer = self
            .asked(
                Method::Post,
                LOGIN,
                Some(body.to_string()),
                presented.as_deref(),
            )
            .await?;
        if matches!(answer.status, 401 | 429) {
            let came_to = self.unopened(&answer);
            if !spent(&answer) {
                kept.refused(answer);
            }
            return came_to;
        }
        let accepted: Accepted = self
            .endpoint
            .decode(&answer, "Trackarr's sign-in could not be read")?;
        let cookies = self.cookies(&answer)?;
        let marked = set(&cookies, COOKIE).filter(|mark| recalled.as_deref() != Some(*mark));
        if let Some(mark) = marked {
            if let Err(why) = self.known.remember(mark).await {
                self.told.tell(&format!("{UNKEPT}: {why}"));
            }
        }
        kept.opened(cookies.clone());
        Ok(SignedIn::Session {
            cookies,
            administrator: accepted.user.is_admin,
        })
    }

    /// What a sign-in that opened no session came to: too many sent, a second factor asked
    /// for once the password was proven, a challenge Trackarr no longer holds, or the name
    /// and password refused.
    fn unopened(&self, answer: &Response) -> Result<SignedIn, Failure> {
        if answer.status == 429 {
            return Err(self.endpoint.refusal(answer));
        }
        if spent(answer) {
            return Err(self.endpoint.refused(CHALLENGE_SPENT));
        }
        Ok(
            match refusal(answer).data.and_then(|beside| beside.two_factor) {
                Some(_) => SignedIn::SecondFactor,
                None => SignedIn::Refused,
            },
        )
    }

    /// The cookies `answer` sets, as a `Cookie` header carries them back.
    fn cookies(&self, answer: &Response) -> Result<String, Failure> {
        let cookies: Vec<&str> = answer
            .headers
            .iter()
            .filter(|(name, _)| name.eq_ignore_ascii_case("set-cookie"))
            .filter_map(|(_, value)| value.split(';').next())
            .map(str::trim)
            .filter(|cookie| cookie.contains('='))
            .collect();
        if cookies.is_empty() {
            return Err(self.endpoint.refused("Trackarr's sign-in set no session"));
        }
        Ok(cookies.join("; "))
    }

    /// The Torznab key of the administrator lemonfiber registered, read signed in as it.
    pub(super) async fn administrators_key(&self) -> Result<String, Failure> {
        let mut kept = self.kept().await;
        let signed = match kept.session() {
            Some(cookies) => {
                let status = self.status(Some(cookies)).await?;
                self.resumed(&mut kept, &status).await?
            }
            None => self.signed_in(&mut kept).await?,
        };
        let cookies = match signed {
            SignedIn::Session {
                cookies,
                administrator: true,
            } => cookies,
            SignedIn::SecondFactor => return Err(self.endpoint.refused(SECOND_FACTOR)),
            SignedIn::Session { .. } | SignedIn::Refused => {
                return Err(self.endpoint.refused(NOT_OURS))
            }
        };
        let answer = self
            .asked(Method::Get, API_KEY, None, Some(&cookies))
            .await?;
        let keyed: Keyed = self
            .endpoint
            .decode(&answer, "Trackarr's Torznab key could not be read")?;
        keyed
            .api_key
            .filter(|key| super::keyed(key))
            .ok_or_else(|| {
                self.endpoint
                    .refused("Trackarr answered no Torznab key in the shape it makes one")
            })
    }
}

/// What Trackarr's refusal `answer` says, nothing where it is not written as one.
fn refusal(answer: &Response) -> Refusal {
    serde_json::from_str(&answer.body).unwrap_or_default()
}

/// Whether `answer` refuses a sign-in because Trackarr no longer holds its challenge.
fn spent(answer: &Response) -> bool {
    refusal(answer).message == CHALLENGE_SPENT
}

/// The value `cookies`, as a `Cookie` header carries them, holds for the cookie `name`.
fn set<'a>(cookies: &'a str, name: &str) -> Option<&'a str> {
    cookies
        .split("; ")
        .filter_map(|cookie| cookie.split_once('='))
        .find(|(named, _)| *named == name)
        .map(|(_, value)| value)
}

#[cfg(test)]
mod tests;

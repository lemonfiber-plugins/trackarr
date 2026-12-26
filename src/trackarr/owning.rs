//! Who holds Trackarr's administrator, and claiming it. Trackarr makes the first account
//! registered its administrator and closes its registration behind it
//! (`server/api/auth/register.post.ts`), so the claim registers the administrator lemonfiber
//! minted while Trackarr holds no account at all, through the sign-up its own page sends.

use std::time::Duration;

use async_trait::async_trait;
use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{Claim, Failure, Owner, Ownership, Unheld};
use serde::Deserialize;

use super::signing::{Accepted, Account, SignedIn};
use super::{deriving, Trackarr, ADMINISTRATOR};

/// Where Trackarr says whether it holds an account at all.
pub(super) const STATUS: &str = "/api/auth/status";

/// Where Trackarr hands out the proof of work its sign-up asks for.
pub(super) const POW: &str = "/api/auth/pow";

/// Where Trackarr takes a sign-up.
pub(super) const REGISTER: &str = "/api/auth/register";

/// How long a proof of work is worked at: within the 300 seconds Trackarr holds its
/// challenge for (`server/utils/pow.ts`).
const WORKED_WITHIN: Duration = Duration::from_secs(240);

/// Why `claimed_by` and `opt_out` are not offered.
pub const CLAIMED_ITSELF: &str =
    "Trackarr is claimed with the administrator lemonfiber minted for this plugin, which no outside service holds";

/// What Trackarr says of itself, and of the session it is asked under.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Status {
    needs_setup: bool,
    /// The account the session is signed in as, while Trackarr honours it.
    #[serde(default)]
    pub(super) user: Option<Account>,
}

/// What registering the administrator lemonfiber minted came to.
enum Registered {
    /// Trackarr took it as its administrator.
    Administrator,
    /// Trackarr took it as an account that is not its administrator.
    Member,
    /// Trackarr took nothing, saying why.
    Refused(Failure),
}

/// The proof of work Trackarr asks a sign-up for.
#[derive(Deserialize)]
struct Asked {
    challenge: String,
    difficulty: u32,
}

impl Trackarr {
    /// What Trackarr says of itself, asked carrying `cookies` where there are some.
    pub(super) async fn status(&self, cookies: Option<&str>) -> Result<Status, Failure> {
        let answer = self.asked(Method::Get, STATUS, None, cookies).await?;
        self.endpoint.decode(
            &answer,
            "whether Trackarr holds an account could not be read",
        )
    }

    /// Register the administrator lemonfiber minted.
    async fn registered(&self) -> Result<Registered, Failure> {
        let password = self
            .password
            .key()
            .map_err(|why| self.endpoint.refused(&why))?;
        let panic = self
            .panic
            .key()
            .map_err(|why| self.endpoint.refused(&why))?;
        let asked: Asked = self.endpoint.decode(
            &self.sent(Method::Get, POW, None).await?,
            "Trackarr's proof of work could not be read",
        )?;
        let (challenge, bits) = (asked.challenge.clone(), asked.difficulty);
        let (worked, made) = tokio::task::spawn_blocking(move || {
            let worked = deriving::worked(&challenge, bits, WORKED_WITHIN)?;
            Some((worked, deriving::credentials(&password)))
        })
        .await
        .ok()
        .flatten()
        .ok_or_else(|| {
            self.endpoint.refused(&format!(
                "Trackarr's proof of work of {bits} bits was not found within {} seconds",
                WORKED_WITHIN.as_secs()
            ))
        })?;
        let body = serde_json::json!({
            "username": ADMINISTRATOR,
            "authSalt": made.salt,
            "authVerifier": made.verifier,
            "powChallenge": asked.challenge,
            "powNonce": worked.nonce,
            "powHash": worked.hash,
            "panicPassword": panic,
        });
        let answer = self
            .sent(Method::Post, REGISTER, Some(body.to_string()))
            .await?;
        if !answer.is_success() {
            return Ok(Registered::Refused(self.endpoint.refusal(&answer)));
        }
        let accepted: Accepted = self
            .endpoint
            .decode(&answer, "the account Trackarr registered could not be read")?;
        Ok(if accepted.user.is_admin {
            Registered::Administrator
        } else {
            Registered::Member
        })
    }

    /// Why `claimed_by` and `opt_out` are not offered.
    fn claimed_itself() -> Failure {
        Failure::Unsupported {
            service: super::SERVICE.to_owned(),
            detail: CLAIMED_ITSELF.to_owned(),
        }
    }
}

#[async_trait]
impl Ownership for Trackarr {
    async fn owner(&self) -> Result<Owner, Failure> {
        let mut kept = self.kept().await;
        let status = self.status(kept.session()).await?;
        if status.needs_setup {
            kept.forget();
            return Ok(Owner::Open);
        }
        Ok(match self.resumed(&mut kept, &status).await? {
            SignedIn::Session {
                administrator: true,
                ..
            }
            | SignedIn::SecondFactor => Owner::Ours,
            SignedIn::Session { .. } | SignedIn::Refused => Owner::Theirs,
        })
    }

    async fn claim(&self) -> Result<Claim, Failure> {
        let held = self.owner().await?;
        if held != Owner::Open {
            return Ok(Claim::Held(held));
        }
        match self.registered().await? {
            Registered::Administrator => Ok(Claim::Held(Owner::Ours)),
            Registered::Member => Ok(Claim::Held(self.owner().await?)),
            Registered::Refused(refusal) => match self.owner().await? {
                Owner::Open => Err(refusal),
                held => Ok(Claim::Held(held)),
            },
        }
    }

    async fn claimed_by(&self) -> Result<Option<String>, Failure> {
        Err(Self::claimed_itself())
    }

    async fn opt_out(&self) -> Result<Vec<Unheld>, Failure> {
        Err(Self::claimed_itself())
    }
}

#[cfg(test)]
mod tests;

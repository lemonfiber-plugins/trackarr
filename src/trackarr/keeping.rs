//! What the adapter keeps of its last sign-in, in memory alone. Trackarr takes ten sign-ins
//! from one address in five minutes and counts the ones it refuses for being too many
//! (`server/utils/rateLimit.ts`), so a sign-in for every question soon has them all refused,
//! and asking again keeps them refused. One session answers every question while Trackarr
//! honours it and the adapter holds the password it was opened with, and an answer that
//! opened none stands for [`STANDS`] before another sign-in is sent.

use std::time::Duration;

use lemonfiber_ports::http::Response;
use tokio::time::Instant;

/// How long an answer that opened no session stands: five sign-ins in the five minutes
/// Trackarr takes ten in.
pub(super) const STANDS: Duration = Duration::from_secs(60);

/// What is kept of the last sign-in, and the password it was sent under.
#[derive(Default)]
pub(super) struct Kept {
    password: Option<String>,
    left: Left,
}

/// What the last sign-in left.
#[derive(Default)]
enum Left {
    /// Nothing that still counts.
    #[default]
    Nothing,
    /// The cookies the session it opened is carried in.
    Session(String),
    /// Trackarr's answer to it, which opened no session, and when it was given.
    Unopened(Response, Instant),
}

impl Kept {
    /// Forget what was left under any password but `password`, the one held now.
    pub(super) fn under(&mut self, password: Option<String>) {
        if self.password != password {
            *self = Self {
                password,
                left: Left::Nothing,
            };
        }
    }

    /// Forget what was left.
    pub(super) fn forget(&mut self) {
        self.left = Left::Nothing;
    }

    /// Keep the session carried in `cookies`.
    pub(super) fn opened(&mut self, cookies: String) {
        self.left = Left::Session(cookies);
    }

    /// Keep `answer`, given now, which opened no session.
    pub(super) fn refused(&mut self, answer: Response) {
        self.left = Left::Unopened(answer, Instant::now());
    }

    /// The cookies of the session kept.
    pub(super) fn session(&self) -> Option<&str> {
        match &self.left {
            Left::Session(cookies) => Some(cookies),
            Left::Nothing | Left::Unopened(..) => None,
        }
    }

    /// The answer that opened no session, while it stands.
    pub(super) fn unopened(&self) -> Option<&Response> {
        match &self.left {
            Left::Unopened(answer, given) if given.elapsed() < STANDS => Some(answer),
            Left::Nothing | Left::Session(_) | Left::Unopened(..) => None,
        }
    }
}

//! No credential, mark or session the adapter holds or reads reaches a line it tells or a
//! refusal it answers. The tests count what leaked and never print it.

use std::sync::Arc;

use lemonfiber_ports::service::{Ownership as _, Sourcing as _};

use super::deriving::credentials;
use super::keeping::Kept;
use super::signing::UNKEPT;
use super::testing::standing::{mark_of, Standing};
use super::testing::{keeping, Directory, Heard, PANIC, PASSWORD, THEIRS};
use super::ADMINISTRATOR;

/// Every Trackarr the adapter meets: fresh, its own, asking a second factor, its own but no
/// administrator, somebody else's, refusing sign-ups, pausing sign-ins, and raced to its
/// first account.
fn trackarrs() -> Vec<Arc<Standing>> {
    let factored = Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), true);
    factored.asking_a_second_factor();
    let paused = Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), true);
    paused.pausing_sign_ins();
    vec![
        Standing::fresh(4),
        Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), true),
        factored,
        Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), false),
        Standing::registered_by_its_page(ADMINISTRATOR, THEIRS.as_str(), true),
        Standing::refusing_sign_ups(400, "Registration failed"),
        paused,
        Standing::taken_first_by(ADMINISTRATOR, THEIRS.as_str(), true),
    ]
}

/// What `standing` holds or was sent that is a secret: the passwords, the verifier, the
/// mark, each key and each cookie.
fn secrets(standing: &Standing) -> Vec<String> {
    let made = credentials(PASSWORD.as_str());
    let mut secrets = vec![
        PASSWORD.as_str().to_owned(),
        PANIC.as_str().to_owned(),
        made.verifier,
        mark_of(ADMINISTRATOR),
    ];
    secrets.extend(
        standing
            .accounts()
            .into_iter()
            .filter_map(|account| account.key),
    );
    secrets.extend(standing.requests().iter().flat_map(|request| {
        request
            .headers
            .iter()
            .filter(|(name, _)| name == "cookie")
            .flat_map(|(_, value)| {
                value
                    .split("; ")
                    .filter_map(|cookie| cookie.split_once('=').map(|(_, value)| value.to_owned()))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    }));
    secrets
}

#[tokio::test]
async fn no_secret_reaches_a_line_told_or_a_refusal_answered() {
    let mut asked = 0;
    for standing in trackarrs() {
        let directory = Directory::new();
        let heard = Heard::new();
        let adapter = keeping(
            standing.clone(),
            &directory.path().join("not there"),
            heard.clone(),
        );
        let mut said = vec![
            format!("{:?}", adapter.claim().await),
            format!("{:?}", adapter.owner().await),
            format!("{:?}", adapter.claimed_by().await),
            format!("{:?}", adapter.opt_out().await),
            format!("{:?}", adapter.signed_in(&mut Kept::default()).await),
            format!("{:?}", adapter.torznab().await.err()),
            format!("{:?}", adapter.administrators_key().await.err()),
        ];
        said.extend(heard.lines());
        let secrets = secrets(&standing);
        asked += secrets.len();
        let leaked = said
            .iter()
            .filter(|said| secrets.iter().any(|secret| said.contains(secret.as_str())))
            .count();
        assert_eq!(leaked, 0);
    }
    assert!(asked >= 8 * 4);
}

#[tokio::test]
async fn a_mark_that_cannot_be_kept_is_told_naming_why_and_never_the_mark() {
    let directory = Directory::new();
    let heard = Heard::new();
    let standing = Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), true);
    let adapter = keeping(
        standing.clone(),
        &directory.path().join("not there"),
        heard.clone(),
    );
    assert!(adapter.torznab().await.is_ok());
    let lines = heard.lines();
    assert_eq!(lines.len(), 1);
    assert!(lines.iter().all(|line| line.starts_with(UNKEPT)));
    let mark = mark_of(ADMINISTRATOR);
    assert!(!lines.iter().any(|line| line.contains(mark.as_str())));
}

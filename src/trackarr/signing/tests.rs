use std::sync::{Arc, Mutex, PoisonError};

use lemonfiber_adapter_kit::credential::Holding;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{Failure, Owner, Ownership as _, Sourcing as _};
use serde_json::Value;

use super::{SignedIn, API_KEY, CHALLENGE, CHALLENGE_SPENT, LOGIN, NOT_OURS, SECOND_FACTOR};
use crate::trackarr::deriving::credentials;
use crate::trackarr::keeping::{Kept, STANDS};
use crate::trackarr::known::{Known, COOKIE};
use crate::trackarr::testing::standing::{mark_of, Standing, SESSION, SIGN_INS};
use crate::trackarr::testing::{keeping, trackarr, Directory, Heard, AT, PANIC, PASSWORD, THEIRS};
use crate::trackarr::{Trackarr, ADMINISTRATOR};

/// Trackarr's salt and challenge for the administrator lemonfiber registered.
fn given() -> Answer {
    Answer::reply(
        200,
        format!(
            r#"{{"salt":"{}","challenge":"{}"}}"#,
            credentials(PASSWORD.as_str()).salt,
            "c".repeat(64)
        ),
    )
}

fn detail<T: std::fmt::Debug>(said: Result<T, Failure>) -> String {
    match said {
        Err(Failure::Refused { detail, .. }) => detail,
        other => format!("{other:?}"),
    }
}

#[tokio::test]
async fn it_signs_in_as_the_administrator_with_the_verifier_its_password_makes_under_its_salt() {
    let standing = Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), true);
    let session = match trackarr(standing.clone())
        .signed_in(&mut Kept::default())
        .await
    {
        Ok(SignedIn::Session {
            cookies,
            administrator,
        }) => Some((cookies, administrator)),
        _ => None,
    };
    assert!(session
        .as_ref()
        .is_some_and(|(_, administrator)| *administrator));
    let cookies = session.map(|(cookies, _)| cookies).unwrap_or_default();
    assert!(cookies.starts_with(&format!("{SESSION}=")));
    assert!(cookies.ends_with(&format!("; {COOKIE}={}", mark_of(ADMINISTRATOR))));
    assert_eq!(standing.paths(), [CHALLENGE, LOGIN]);
    let asked = standing.requests();
    assert!(asked
        .first()
        .is_some_and(|request| request.url.ends_with("?username=lemonfiber")));
    let sent: Option<Value> = asked
        .get(1)
        .and_then(|request| request.body.as_deref())
        .and_then(|body| serde_json::from_str(body).ok());
    let fields: Vec<String> = sent
        .as_ref()
        .and_then(Value::as_object)
        .map(|fields| fields.keys().cloned().collect())
        .unwrap_or_default();
    assert_eq!(fields, ["challenge", "username", "verifier"]);
    let carried = asked.iter().any(|request| {
        request.url.contains(PASSWORD.as_str())
            || request
                .body
                .as_deref()
                .is_some_and(|body| body.contains(PASSWORD.as_str()))
    });
    assert!(!carried, "the password itself was sent to Trackarr");
}

#[tokio::test]
async fn an_account_that_is_not_the_administrator_signs_in_as_no_administrator() {
    let said = trackarr(Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), false))
        .signed_in(&mut Kept::default())
        .await;
    assert!(matches!(
        said,
        Ok(SignedIn::Session {
            administrator: false,
            ..
        })
    ));
}

#[tokio::test]
async fn no_sign_in_is_sent_where_the_account_under_the_name_was_not_registered_with_the_password()
{
    for standing in [
        Standing::registered_by_its_page("someone", PASSWORD.as_str(), true),
        Standing::registered_by_its_page(ADMINISTRATOR, THEIRS.as_str(), true),
        Standing::registered_by_its_page(ADMINISTRATOR, PASSWORD.as_str(), true),
        Standing::held_by(ADMINISTRATOR, THEIRS.as_str(), true),
    ] {
        assert_eq!(
            trackarr(standing.clone())
                .signed_in(&mut Kept::default())
                .await
                .ok(),
            Some(SignedIn::Refused)
        );
        assert_eq!(standing.paths(), [CHALLENGE]);
        assert!(standing.failed_sign_ins().is_empty());
    }
}

#[tokio::test]
async fn a_sign_in_trackarr_refuses_once_the_salt_is_lemonfibers_is_refused() {
    let fake = Fake::by_route_in_turn(vec![
        (Method::Get, CHALLENGE, vec![given()]),
        (
            Method::Post,
            LOGIN,
            vec![Answer::reply(
                401,
                r#"{"statusCode":401,"message":"Invalid credentials"}"#,
            )],
        ),
    ]);
    assert_eq!(
        trackarr(fake).signed_in(&mut Kept::default()).await.ok(),
        Some(SignedIn::Refused)
    );
}

#[tokio::test]
async fn the_mark_trackarr_sets_is_kept_and_presented_so_a_paused_name_still_signs_in() {
    let directory = Directory::new();
    let standing = Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), true);
    let heard = Heard::new();
    let adapter = keeping(standing.clone(), directory.path(), heard.clone());
    assert!(matches!(
        adapter.signed_in(&mut Kept::default()).await,
        Ok(SignedIn::Session { .. })
    ));
    let mark = mark_of(ADMINISTRATOR);
    assert!(Known::in_directory(directory.path())
        .recalled()
        .await
        .is_some_and(|kept| kept == mark));
    assert!(heard.lines().is_empty());
    standing.pausing_sign_ins();
    assert!(matches!(
        adapter.signed_in(&mut Kept::default()).await,
        Ok(SignedIn::Session { .. })
    ));
    let presented = format!("{COOKIE}={mark}");
    let carried = standing
        .requests()
        .iter()
        .filter(|request| {
            request.url.ends_with(LOGIN)
                && request
                    .headers
                    .iter()
                    .any(|(name, value)| name == "cookie" && *value == presented)
        })
        .count();
    assert_eq!(carried, 1);
    assert!(matches!(
        trackarr(standing).signed_in(&mut Kept::default()).await,
        Err(Failure::Unavailable { .. })
    ));
}

#[tokio::test]
async fn a_second_factor_asked_once_the_password_is_proven_is_said_so() {
    let standing = Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), true);
    standing.asking_a_second_factor();
    assert_eq!(
        trackarr(standing)
            .signed_in(&mut Kept::default())
            .await
            .ok(),
        Some(SignedIn::SecondFactor)
    );
}

#[tokio::test]
async fn a_challenge_trackarr_no_longer_holds_is_refused_rather_than_read_as_anyone_s() {
    let fake = Fake::by_route_in_turn(vec![
        (Method::Get, CHALLENGE, vec![given()]),
        (
            Method::Post,
            LOGIN,
            vec![Answer::reply(
                401,
                format!(r#"{{"statusCode":401,"message":"{CHALLENGE_SPENT}"}}"#),
            )],
        ),
    ]);
    assert_eq!(
        detail(trackarr(fake).signed_in(&mut Kept::default()).await),
        CHALLENGE_SPENT
    );
}

#[tokio::test]
async fn a_refusal_trackarr_did_not_write_as_json_is_a_refused_sign_in() {
    let fake = Fake::by_route_in_turn(vec![
        (Method::Get, CHALLENGE, vec![given()]),
        (
            Method::Post,
            LOGIN,
            vec![Answer::reply(401, "Unauthorized")],
        ),
    ]);
    assert_eq!(
        trackarr(fake).signed_in(&mut Kept::default()).await.ok(),
        Some(SignedIn::Refused)
    );
}

#[tokio::test]
async fn what_cannot_be_read_or_used_is_refused_and_a_busy_trackarr_is_unavailable() {
    let cases = [
        (
            Answer::reply(200, "not json"),
            None,
            "Trackarr's salt and challenge could not be read: the answer is not in the shape expected at line 1 column 2",
        ),
        (
            given(),
            Some(Answer::reply(200, r#"{"success":true,"user":{"isAdmin":true}}"#)),
            "Trackarr's sign-in set no session",
        ),
        (
            given(),
            Some(Answer::reply(200, r#"{"success":true}"#)),
            "Trackarr's sign-in could not be read: the answer is not in the shape expected at line 1 column 16",
        ),
    ];
    for (challenge, login, said) in cases {
        let fake = Fake::by_route_in_turn(vec![
            (Method::Get, CHALLENGE, vec![challenge]),
            (Method::Post, LOGIN, login.into_iter().collect()),
        ]);
        assert_eq!(
            detail(trackarr(fake).signed_in(&mut Kept::default()).await),
            said
        );
    }
    for (status, failure) in [(429, "Unavailable"), (403, "Unauthorised")] {
        let fake = Fake::by_route_in_turn(vec![
            (Method::Get, CHALLENGE, vec![given()]),
            (Method::Post, LOGIN, vec![Answer::reply(status, "{}")]),
        ]);
        assert!(
            format!("{:?}", trackarr(fake).signed_in(&mut Kept::default()).await).contains(failure)
        );
    }
}

#[tokio::test]
async fn the_administrators_key_is_read_under_its_session_and_made_once() {
    let standing = Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), true);
    let first = trackarr(standing.clone()).administrators_key().await.ok();
    let again = trackarr(standing.clone()).administrators_key().await.ok();
    assert!(first.is_some());
    assert!(first.is_some_and(|key| again.is_some_and(|other| other == key)));
    assert_eq!(
        standing.paths(),
        [CHALLENGE, LOGIN, API_KEY, CHALLENGE, LOGIN, API_KEY]
    );
    assert!(standing.requests().iter().all(|request| {
        !request.url.ends_with(API_KEY)
            || request
                .headers
                .iter()
                .any(|(name, value)| name == "cookie" && value.starts_with(&format!("{SESSION}=")))
    }));
}

#[tokio::test]
async fn no_key_is_read_where_the_administrator_is_not_lemonfibers_or_asks_a_second_factor() {
    let factored = Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), true);
    factored.asking_a_second_factor();
    for (standing, said) in [
        (
            Standing::held_by("someone", PASSWORD.as_str(), true),
            NOT_OURS,
        ),
        (
            Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), false),
            NOT_OURS,
        ),
        (factored, SECOND_FACTOR),
    ] {
        assert_eq!(
            detail(trackarr(standing.clone()).administrators_key().await),
            said
        );
        assert!(!standing.paths().iter().any(|path| path == API_KEY));
    }
}

#[tokio::test]
async fn a_key_not_in_trackarrs_shape_or_a_session_it_refuses_is_not_handed_on() {
    let signed = || Answer::Headed {
        status: 200,
        headers: vec![("set-cookie".to_owned(), format!("{SESSION}=s; Path=/"))],
        body: r#"{"success":true,"user":{"isAdmin":true}}"#.to_owned(),
    };
    for (keyed, said) in [
        (
            Answer::reply(200, r#"{"apiKey":null}"#),
            "Trackarr answered no Torznab key in the shape it makes one",
        ),
        (
            Answer::reply(200, r#"{"apiKey":"0011"}"#),
            "Trackarr answered no Torznab key in the shape it makes one",
        ),
        (
            Answer::reply(401, r#"{"message":"Unauthorized"}"#),
            "Err(Unauthorised { service: \"trackarr\" })",
        ),
    ] {
        let fake = Fake::by_route_in_turn(vec![
            (Method::Get, CHALLENGE, vec![given()]),
            (Method::Post, LOGIN, vec![signed()]),
            (Method::Get, API_KEY, vec![keyed]),
        ]);
        assert_eq!(detail(trackarr(fake).administrators_key().await), said);
    }
}

/// How many sign-ins `standing` was sent.
fn sign_ins(standing: &Standing) -> usize {
    standing
        .paths()
        .iter()
        .filter(|path| *path == LOGIN)
        .count()
}

#[tokio::test]
async fn one_sign_in_answers_more_questions_than_trackarr_takes_sign_ins() {
    let standing = Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), true);
    let adapter = trackarr(standing.clone());
    for _ in 0..=SIGN_INS {
        assert_eq!(adapter.owner().await.ok(), Some(Owner::Ours));
        assert!(adapter.torznab().await.is_ok());
    }
    assert_eq!(sign_ins(&standing), 1);
}

#[tokio::test]
async fn questions_asked_at_once_share_one_sign_in() {
    let standing = Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), true);
    let adapter = trackarr(standing.clone());
    let (owner, api, key) = tokio::join!(
        adapter.owner(),
        adapter.torznab(),
        adapter.administrators_key()
    );
    assert_eq!(owner.ok(), Some(Owner::Ours));
    assert!(api.is_ok() && key.is_ok());
    assert_eq!(sign_ins(&standing), 1);
}

#[tokio::test]
async fn a_session_trackarr_revoked_is_signed_in_to_again() {
    let standing = Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), true);
    let adapter = trackarr(standing.clone());
    assert_eq!(adapter.owner().await.ok(), Some(Owner::Ours));
    standing.revoking_sessions();
    assert_eq!(adapter.owner().await.ok(), Some(Owner::Ours));
    assert_eq!(sign_ins(&standing), 2);
    standing.revoking_sessions();
    assert!(adapter.administrators_key().await.is_ok());
    assert_eq!(sign_ins(&standing), 3);
}

#[tokio::test]
async fn a_session_kept_never_outlives_what_trackarr_says_of_its_account() {
    let standing = Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), true);
    let adapter = trackarr(standing.clone());
    assert_eq!(adapter.owner().await.ok(), Some(Owner::Ours));
    standing.demoting();
    assert_eq!(adapter.owner().await.ok(), Some(Owner::Theirs));
    assert_eq!(detail(adapter.administrators_key().await), NOT_OURS);
    standing.emptied();
    assert_eq!(adapter.owner().await.ok(), Some(Owner::Open));
    assert_eq!(sign_ins(&standing), 1);
}

#[tokio::test(start_paused = true)]
async fn an_answer_that_opened_no_session_stands_a_while_before_another_sign_in_is_sent() {
    let standing = Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), true);
    standing.asking_a_second_factor();
    let adapter = trackarr(standing.clone());
    for _ in 0..=SIGN_INS {
        assert_eq!(adapter.owner().await.ok(), Some(Owner::Ours));
        assert_eq!(detail(adapter.administrators_key().await), SECOND_FACTOR);
    }
    assert_eq!(sign_ins(&standing), 1);
    tokio::time::advance(STANDS).await;
    assert_eq!(adapter.owner().await.ok(), Some(Owner::Ours));
    assert_eq!(sign_ins(&standing), 2);
}

#[tokio::test(start_paused = true)]
async fn sign_ins_refused_for_being_too_many_are_left_alone_until_trackarr_takes_one_again() {
    let standing = Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), true);
    for _ in 0..SIGN_INS {
        assert!(trackarr(standing.clone()).owner().await.is_ok());
    }
    let adapter = trackarr(standing.clone());
    for _ in 0..=SIGN_INS {
        assert!(matches!(
            adapter.owner().await,
            Err(Failure::Unavailable { .. })
        ));
    }
    assert_eq!(sign_ins(&standing), SIGN_INS + 1);
    standing.forgetting_sign_ins();
    tokio::time::advance(STANDS).await;
    assert_eq!(adapter.owner().await.ok(), Some(Owner::Ours));
}

/// A password held that is written over, as the core writes over the one it minted.
struct Rewritten(Mutex<Result<String, String>>);

impl Rewritten {
    fn over(&self, held: Result<String, String>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = held;
    }
}

impl Holding for Rewritten {
    fn key(&self) -> Result<String, String> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

#[tokio::test]
async fn a_session_opened_with_a_password_no_longer_held_answers_nothing() {
    let standing = Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), true);
    let held = Arc::new(Rewritten(Mutex::new(Ok(PASSWORD.as_str().to_owned()))));
    let adapter = Trackarr::new(
        standing.clone(),
        AT.to_owned(),
        held.clone(),
        Arc::new(PANIC.as_str().to_owned()),
        Known::in_directory(&std::env::temp_dir().join("trackarr-adapter-keeps-no-mark")),
        Heard::new(),
    );
    assert_eq!(adapter.owner().await.ok(), Some(Owner::Ours));
    held.over(Ok(THEIRS.as_str().to_owned()));
    assert_eq!(adapter.owner().await.ok(), Some(Owner::Theirs));
    held.over(Err("no password is held".to_owned()));
    assert_eq!(detail(adapter.owner().await), "no password is held");
    assert_eq!(sign_ins(&standing), 1);
}

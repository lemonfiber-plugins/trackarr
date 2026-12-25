//! The stand-in refuses what Trackarr's v1.6.2 source refuses, so a test passing against it
//! did not pass by sending what Trackarr would turn away.

use std::sync::Arc;

use lemonfiber_ports::http::{Http as _, Method, Request};
use serde_json::{json, Value};

use super::{Standing, PAGE};
use crate::trackarr::testing::{AT, THEIRS};

fn asked(method: Method, url: &str, body: Option<Value>, json: bool) -> Request {
    Request {
        method,
        url: url.to_owned(),
        headers: if json {
            vec![("content-type".to_owned(), "application/json".to_owned())]
        } else {
            Vec::new()
        },
        body: body.map(|body| body.to_string()),
        pinned: None,
        deadline: None,
    }
}

async fn answered(standing: &Arc<Standing>, request: Request) -> (u16, String) {
    standing
        .send(&request)
        .await
        .map(|response| (response.status, response.body))
        .unwrap_or_default()
}

fn message(body: &str) -> String {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|said| {
            said.get("message")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_default()
}

#[tokio::test]
async fn it_answers_only_at_trackarrs_address_and_its_own_paths() {
    let standing = Standing::fresh(0);
    let (status, _) = answered(
        &standing,
        asked(Method::Get, "http://elsewhere/api/health", None, false),
    )
    .await;
    assert_eq!(status, 404);
    let (status, _) = answered(
        &standing,
        asked(Method::Get, &format!("{AT}/nowhere"), None, false),
    )
    .await;
    assert_eq!(status, 404);
    let (status, body) = answered(
        &standing,
        asked(Method::Get, &format!("{AT}/auth/register"), None, false),
    )
    .await;
    assert_eq!((status, body.as_str()), (200, PAGE));
}

#[tokio::test]
async fn a_body_not_sent_as_json_is_refused() {
    let standing = Standing::fresh(0);
    let (status, _) = answered(
        &standing,
        asked(
            Method::Post,
            &format!("{AT}/api/auth/register"),
            Some(json!({})),
            false,
        ),
    )
    .await;
    assert_eq!(status, 415);
}

#[tokio::test]
async fn a_sign_up_missing_a_field_out_of_shape_or_without_its_proof_of_work_is_refused() {
    let standing = Standing::fresh(0);
    let register = format!("{AT}/api/auth/register");
    let proper = json!({
        "username": "lemonfiber",
        "authSalt": "s".repeat(44),
        "authVerifier": "v".repeat(44),
        "powChallenge": "c".repeat(64),
        "powNonce": "0",
        "powHash": "h".repeat(64),
    });
    let (status, body) = answered(
        &standing,
        asked(Method::Post, &register, Some(json!({})), true),
    )
    .await;
    assert_eq!(
        (status, message(&body)),
        (400, "username: Required".to_owned())
    );
    let mut short = proper.clone();
    if let Some(name) = short.get_mut("username") {
        *name = json!("lf");
    }
    let (status, body) =
        answered(&standing, asked(Method::Post, &register, Some(short), true)).await;
    assert_eq!(
        (status, message(&body)),
        (400, "a field is not in the shape Trackarr takes".to_owned())
    );
    let (status, body) = answered(
        &standing,
        asked(Method::Post, &register, Some(proper), true),
    )
    .await;
    assert_eq!(
        (status, message(&body)),
        (
            400,
            "Invalid or expired proof of work. Please refresh and try again.".to_owned()
        )
    );
}

#[tokio::test]
async fn the_first_sign_up_without_a_panic_password_is_refused() {
    let standing = Standing::fresh(0);
    let (_, proof) = answered(
        &standing,
        asked(Method::Get, &format!("{AT}/api/auth/pow"), None, false),
    )
    .await;
    let challenge = serde_json::from_str::<Value>(&proof)
        .ok()
        .and_then(|said| {
            said.get("challenge")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_default();
    let worked = crate::trackarr::deriving::worked(&challenge, 0, std::time::Duration::ZERO);
    let (status, body) = answered(
        &standing,
        asked(
            Method::Post,
            &format!("{AT}/api/auth/register"),
            Some(json!({
                "username": "lemonfiber",
                "authSalt": "s".repeat(44),
                "authVerifier": "v".repeat(44),
                "powChallenge": challenge,
                "powNonce": worked.as_ref().map(|worked| worked.nonce.clone()),
                "powHash": worked.map(|worked| worked.hash),
            })),
            true,
        ),
    )
    .await;
    assert_eq!(
        (status, message(&body)),
        (
            400,
            "Panic password is required for admin account".to_owned()
        )
    );
    assert!(standing.accounts().is_empty());
}

#[tokio::test]
async fn a_challenge_or_sign_in_missing_what_trackarr_reads_is_refused() {
    let standing = Standing::fresh(0);
    let login = format!("{AT}/api/auth/login");
    let (status, _) = answered(
        &standing,
        asked(
            Method::Get,
            &format!("{AT}/api/auth/challenge"),
            None,
            false,
        ),
    )
    .await;
    assert_eq!(status, 400);
    let (status, body) = answered(
        &standing,
        asked(Method::Post, &login, Some(json!({})), true),
    )
    .await;
    assert_eq!(
        (status, message(&body)),
        (400, "username: Required".to_owned())
    );
    let (status, body) = answered(
        &standing,
        asked(
            Method::Post,
            &login,
            Some(json!({"username": "lemonfiber", "challenge": "c"})),
            true,
        ),
    )
    .await;
    assert_eq!(
        (status, message(&body)),
        (
            400,
            "The login form was updated: please reload the page".to_owned()
        )
    );
}

#[tokio::test]
async fn the_key_is_answered_to_no_caller_without_a_session() {
    let standing = Standing::fresh(0);
    let (status, _) = answered(
        &standing,
        asked(Method::Get, &format!("{AT}/api/auth/api-key"), None, false),
    )
    .await;
    assert_eq!(status, 401);
}

#[tokio::test]
async fn a_sign_in_with_a_challenge_never_handed_out_is_refused() {
    let standing = Standing::fresh(0);
    let (status, body) = answered(
        &standing,
        asked(
            Method::Post,
            &format!("{AT}/api/auth/login"),
            Some(json!({"username": "lemonfiber", "challenge": "c", "verifier": "v"})),
            true,
        ),
    )
    .await;
    assert_eq!(
        (status, message(&body)),
        (401, "Invalid or expired challenge".to_owned())
    );
}

#[tokio::test]
async fn a_sign_in_it_refuses_is_counted_against_the_name_signed_in_to() {
    let standing = Standing::registered_by_its_page("someone", THEIRS.as_str(), true);
    let (_, given) = answered(
        &standing,
        asked(
            Method::Get,
            &format!("{AT}/api/auth/challenge?username=someone"),
            None,
            false,
        ),
    )
    .await;
    let challenge = serde_json::from_str::<Value>(&given)
        .ok()
        .and_then(|said| {
            said.get("challenge")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_default();
    let (status, body) = answered(
        &standing,
        asked(
            Method::Post,
            &format!("{AT}/api/auth/login"),
            Some(json!({"username": "someone", "challenge": challenge, "verifier": "wrong"})),
            true,
        ),
    )
    .await;
    assert_eq!(
        (status, message(&body)),
        (401, "Invalid credentials".to_owned())
    );
    assert_eq!(standing.failed_sign_ins(), ["someone"]);
}

use std::sync::Arc;

use lemonfiber_adapter_kit::credential::{Holding, Upstream};
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{Claim, Failure, Owner, Ownership as _};
use serde_json::Value;

use super::{CLAIMED_ITSELF, POW, REGISTER, STATUS};
use crate::trackarr::deriving::verifier;
use crate::trackarr::known::Known;
use crate::trackarr::signing::{CHALLENGE, LOGIN};
use crate::trackarr::testing::standing::Standing;
use crate::trackarr::testing::{trackarr, AT, PANIC, PASSWORD, THEIRS};
use crate::trackarr::{Trackarr, ADMINISTRATOR, PANIC as PANIC_FIELD, PASSWORD as PASSWORD_FIELD};

const OPEN: &str =
    r#"{"needsSetup":true,"user":null,"registrationOpen":false,"inviteEnabled":false}"#;

fn detail<T: std::fmt::Debug>(said: Result<T, Failure>) -> String {
    match said {
        Err(Failure::Refused { detail, .. }) => detail,
        other => format!("{other:?}"),
    }
}

#[tokio::test]
async fn a_trackarr_holding_no_account_is_open() {
    let standing = Standing::fresh(8);
    assert_eq!(
        trackarr(standing.clone()).owner().await.ok(),
        Some(Owner::Open)
    );
    assert_eq!(standing.paths(), [STATUS]);
}

#[tokio::test]
async fn claiming_registers_the_minted_administrator_through_trackarrs_own_sign_up() {
    let standing = Standing::fresh(8);
    let adapter = trackarr(standing.clone());
    assert_eq!(adapter.claim().await.ok(), Some(Claim::Held(Owner::Ours)));
    assert_eq!(standing.paths(), [STATUS, POW, REGISTER]);
    let accounts = standing.accounts();
    assert_eq!(accounts.len(), 1);
    assert!(accounts.iter().all(|account| {
        account.name == ADMINISTRATOR
            && account.admin
            && account.panic.as_deref() == Some(PANIC.as_str())
            && verifier(PASSWORD.as_str(), &account.salt).as_deref()
                == Some(account.verifier.as_str())
    }));
    let sent: Option<Value> = standing
        .requests()
        .last()
        .and_then(|request| request.body.as_deref())
        .and_then(|body| serde_json::from_str(body).ok());
    let fields: Vec<String> = sent
        .as_ref()
        .and_then(Value::as_object)
        .map(|fields| fields.keys().cloned().collect())
        .unwrap_or_default();
    assert_eq!(
        fields,
        [
            "authSalt",
            "authVerifier",
            "panicPassword",
            "powChallenge",
            "powHash",
            "powNonce",
            "username"
        ]
    );
    let carried = standing.requests().iter().any(|request| {
        request
            .body
            .as_deref()
            .is_some_and(|body| body.contains(PASSWORD.as_str()))
    });
    assert!(!carried, "the password itself was sent to Trackarr");
    assert_eq!(adapter.owner().await.ok(), Some(Owner::Ours));
}

#[tokio::test]
async fn a_claim_of_a_trackarr_already_ours_registers_nothing_more() {
    let standing = Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), true);
    assert_eq!(
        trackarr(standing.clone()).claim().await.ok(),
        Some(Claim::Held(Owner::Ours))
    );
    assert_eq!(standing.paths(), [STATUS, CHALLENGE, LOGIN]);
}

#[tokio::test]
async fn a_trackarr_whose_administrator_somebody_else_registered_is_theirs_and_left_as_it_is() {
    for standing in [
        Standing::registered_by_its_page("someone", THEIRS.as_str(), true),
        Standing::registered_by_its_page(ADMINISTRATOR, THEIRS.as_str(), true),
        Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), false),
    ] {
        let before = standing.accounts().len();
        let adapter = trackarr(standing.clone());
        assert_eq!(adapter.owner().await.ok(), Some(Owner::Theirs));
        assert_eq!(adapter.claim().await.ok(), Some(Claim::Held(Owner::Theirs)));
        assert_eq!(standing.accounts().len(), before);
        assert!(!standing
            .paths()
            .iter()
            .any(|path| path == REGISTER || path == POW));
        assert!(standing.failed_sign_ins().is_empty());
    }
}

#[tokio::test]
async fn an_administrator_asked_for_a_second_factor_once_its_password_is_proven_is_ours() {
    let standing = Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), true);
    standing.asking_a_second_factor();
    assert_eq!(trackarr(standing).owner().await.ok(), Some(Owner::Ours));
}

#[tokio::test]
async fn somebody_registering_first_while_the_claim_works_leaves_trackarr_theirs() {
    for open in [false, true] {
        let standing = Standing::taken_first_by("someone", THEIRS.as_str(), open);
        assert_eq!(
            trackarr(standing.clone()).claim().await.ok(),
            Some(Claim::Held(Owner::Theirs))
        );
        let admins: Vec<String> = standing
            .accounts()
            .into_iter()
            .filter(|account| account.admin)
            .map(|account| account.name)
            .collect();
        assert_eq!(admins, ["someone"]);
    }
    let named_alike = Standing::taken_first_by(ADMINISTRATOR, THEIRS.as_str(), true);
    assert_eq!(
        trackarr(named_alike.clone()).claim().await.ok(),
        Some(Claim::Held(Owner::Theirs))
    );
    assert_eq!(named_alike.accounts().len(), 1);
    assert!(!named_alike.paths().iter().any(|path| path == LOGIN));
    assert!(named_alike.failed_sign_ins().is_empty());
}

#[tokio::test]
async fn a_sign_up_refused_while_trackarr_stays_open_is_refused_in_trackarrs_words() {
    let standing = Standing::refusing_sign_ups(400, "Registration failed");
    assert_eq!(
        detail(trackarr(standing.clone()).claim().await),
        "HTTP 400: Registration failed"
    );
    assert!(standing.accounts().is_empty());
}

#[tokio::test]
async fn a_proof_of_work_beyond_what_trackarr_asks_is_not_worked_at() {
    assert_eq!(
        detail(trackarr(Standing::fresh(33)).claim().await),
        "Trackarr's proof of work of 33 bits was not found within 240 seconds"
    );
}

#[tokio::test]
async fn answers_that_cannot_be_read_are_refused() {
    let cases = [
        (
            vec![(Method::Get, STATUS, vec![Answer::reply(200, "{}")])],
            "whether Trackarr holds an account could not be read: the answer is not in the shape expected at line 1 column 2",
        ),
        (
            vec![
                (Method::Get, STATUS, vec![Answer::reply(200, OPEN)]),
                (Method::Get, POW, vec![Answer::reply(200, "[]")]),
            ],
            "Trackarr's proof of work could not be read: the answer is not in the shape expected at line 1 column 2",
        ),
        (
            vec![
                (Method::Get, STATUS, vec![Answer::reply(200, OPEN)]),
                (
                    Method::Get,
                    POW,
                    vec![Answer::reply(200, r#"{"challenge":"c","difficulty":0}"#)],
                ),
                (Method::Post, REGISTER, vec![Answer::reply(200, "{}")]),
            ],
            "the account Trackarr registered could not be read: the answer is not in the shape expected at line 1 column 2",
        ),
    ];
    for (routes, said) in cases {
        assert_eq!(
            detail(trackarr(Fake::by_route_in_turn(routes)).claim().await),
            said
        );
    }
}

#[tokio::test]
async fn no_password_or_panic_password_held_is_refused_before_anything_is_registered() {
    let nowhere = std::env::temp_dir().join("trackarr-adapter-holds-nothing-to-claim-with");
    let unheld: [(Arc<dyn Holding>, Arc<dyn Holding>); 2] = [
        (
            Arc::new(Upstream::in_directory(&nowhere, PASSWORD_FIELD)),
            Arc::new(PANIC.as_str().to_owned()),
        ),
        (
            Arc::new(PASSWORD.as_str().to_owned()),
            Arc::new(Upstream::in_directory(&nowhere, PANIC_FIELD)),
        ),
    ];
    for (password, panic) in unheld {
        let fake =
            Fake::by_route_in_turn(vec![(Method::Get, STATUS, vec![Answer::reply(200, OPEN)])]);
        let adapter = Trackarr::new(
            fake.clone(),
            AT.to_owned(),
            password,
            panic,
            Known::in_directory(&nowhere),
            crate::trackarr::testing::Heard::new(),
        );
        assert!(detail(adapter.claim().await).contains("upstream.json"));
        assert_eq!(fake.requests().len(), 1);
    }
}

#[tokio::test]
async fn a_trackarr_not_answering_is_unavailable_and_never_open() {
    let silent = trackarr(Fake::silent());
    assert!(matches!(
        silent.owner().await,
        Err(Failure::Unavailable { .. })
    ));
    assert!(matches!(
        silent.claim().await,
        Err(Failure::Unavailable { .. })
    ));
    let gone_quiet = Fake::by_route_in_turn(vec![
        (Method::Get, STATUS, vec![Answer::reply(200, OPEN)]),
        (
            Method::Get,
            POW,
            vec![Answer::reply(200, r#"{"challenge":"c","difficulty":0}"#)],
        ),
        (Method::Post, REGISTER, vec![Answer::Silent]),
    ]);
    assert!(matches!(
        trackarr(gone_quiet).claim().await,
        Err(Failure::Unavailable { .. })
    ));
}

#[tokio::test]
async fn no_outside_account_holds_it_and_no_outside_service_keeps_its_data() {
    let adapter = trackarr(Fake::silent());
    for said in [
        adapter.claimed_by().await.map(|_| ()),
        adapter.opt_out().await.map(|_| ()),
    ] {
        assert!(matches!(
            said,
            Err(Failure::Unsupported { ref detail, .. }) if detail == CLAIMED_ITSELF
        ));
    }
}

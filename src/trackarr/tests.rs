use std::sync::Arc;

use lemonfiber_adapter_kit::credential::Upstream;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{Failure, Sourcing as _};

use super::known::Known;
use super::signing::{API_KEY, CHALLENGE, LOGIN};
use super::testing::standing::Standing;
use super::testing::{trackarr, AT, PASSWORD, SERVING_NONE, TURNED_OFF};
use super::{
    keyed, release_in, Trackarr, ADMINISTRATOR, NO_CATEGORY, PAGE, PANIC as PANIC_FIELD,
    PASSWORD as PASSWORD_FIELD,
};

const CAPS: &str = "/api/torznab/api";

const SERVED: &str = r#"<!DOCTYPE html><html><head><title>Trackarr</title></head><body><div id="__nuxt"></div><script>window.__NUXT__={};window.__NUXT__.config={public:{appVersion:"1.6.2",trackerHttpUrl:"http://tracker.home.arpa:8080/announce"},app:{baseURL:"/",buildId:"b",buildAssetsDir:"/_nuxt/",cdnURL:""}}</script></body></html>"#;

fn detail(failure: Result<impl std::fmt::Debug, Failure>) -> String {
    match failure {
        Err(Failure::Refused { detail, .. }) => detail,
        other => format!("{other:?}"),
    }
}

#[tokio::test]
async fn it_names_itself_and_the_release_its_page_carries() {
    let fake = Fake::by_route_in_turn(vec![(Method::Get, PAGE, vec![Answer::reply(200, SERVED)])]);
    let said = trackarr(fake.clone()).identity().await;
    assert_eq!(
        said.map(|said| (said.name, said.version)).ok(),
        Some(("Trackarr".to_owned(), "1.6.2".to_owned()))
    );
    assert_eq!(fake.requests().len(), 1);
}

#[tokio::test]
async fn a_page_naming_no_release_or_not_answered_is_refused() {
    for (answer, said) in [
        (
            Answer::reply(200, "<html></html>"),
            "Trackarr's page names no release",
        ),
        (
            Answer::reply(200, r#"{"appVersion":""}"#),
            "Trackarr's page names no release",
        ),
        (Answer::reply(502, ""), "Trackarr answered 502 for its page"),
    ] {
        let fake = Fake::by_route_in_turn(vec![(Method::Get, PAGE, vec![answer])]);
        assert_eq!(detail(trackarr(fake).identity().await), said);
    }
}

#[test]
fn the_release_is_read_with_its_name_quoted_or_bare_and_nothing_else_is_taken() {
    assert_eq!(release_in(SERVED).as_deref(), Some("1.6.2"));
    assert_eq!(
        release_in(r#"{"appVersion":"1.7.0-rc.1"}"#).as_deref(),
        Some("1.7.0-rc.1")
    );
    assert_eq!(release_in(r#"appVersion:"1.6.2<script>""#), None);
    assert_eq!(release_in(r#"appVersion:"1.6.2"#), None);
}

#[tokio::test]
async fn its_torznab_api_is_handed_on_with_the_administrators_key_and_each_category() {
    let standing = Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), true);
    let api = trackarr(standing.clone()).torznab().await;
    let key = standing
        .accounts()
        .first()
        .and_then(|account| account.key.clone());
    assert!(key.as_deref().is_some_and(keyed));
    let handed = api.ok();
    assert!(handed
        .as_ref()
        .is_some_and(|api| key.as_deref() == Some(api.api_key.as_str())));
    assert_eq!(
        handed.map(|api| (api.url, api.categories)),
        Some((format!("{AT}{CAPS}"), vec![2000, 5000]))
    );
    assert_eq!(standing.paths(), [CHALLENGE, LOGIN, API_KEY, CAPS]);
    assert!(standing
        .requests()
        .last()
        .is_some_and(|request| request.url == format!("{AT}{CAPS}?t=caps")));
}

#[tokio::test]
async fn capabilities_naming_no_category_hand_on_nothing_and_say_why() {
    let standing = Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), true);
    standing.answering_capabilities(200, SERVING_NONE);
    assert!(matches!(
        trackarr(standing).torznab().await,
        Err(Failure::Unsupported { detail, .. }) if detail == NO_CATEGORY
    ));
}

#[tokio::test]
async fn capabilities_refused_or_not_answered_are_refused_in_trackarrs_words() {
    for ((status, body), said) in [
        (
            (200, TURNED_OFF),
            "Trackarr refused its Torznab capabilities: Torznab API is currently disabled",
        ),
        (
            (429, ""),
            "Trackarr answered 429 for its Torznab capabilities",
        ),
    ] {
        let standing = Standing::held_by(ADMINISTRATOR, PASSWORD.as_str(), true);
        standing.answering_capabilities(status, body);
        assert_eq!(detail(trackarr(standing).torznab().await), said);
    }
}

#[tokio::test]
async fn no_password_held_is_refused_before_trackarr_is_asked() {
    let fake = Fake::silent();
    let nowhere = std::env::temp_dir().join("trackarr-adapter-holds-nothing");
    let unheld = Trackarr::new(
        fake.clone(),
        AT.to_owned(),
        Arc::new(Upstream::in_directory(&nowhere, PASSWORD_FIELD)),
        Arc::new(Upstream::in_directory(&nowhere, PANIC_FIELD)),
        Known::in_directory(&nowhere),
        crate::trackarr::testing::Heard::new(),
    );
    assert!(detail(unheld.torznab().await).contains("upstream.json"));
    assert!(fake.requests().is_empty());
}

#[test]
fn a_key_is_read_only_in_the_shape_trackarr_makes_one() {
    assert!(keyed("tk_00112233445566778899aabbccddeeff00112233"));
    for unkeyed in [
        "00112233445566778899aabbccddeeff00112233",
        "tk_00112233445566778899aabbccddeeff0011223",
        "tk_00112233445566778899AABBCCDDEEFF00112233",
        "tk_0011223344556677889-aabbccddeeff00112233",
    ] {
        assert!(!keyed(unkeyed), "{unkeyed}");
    }
}

#[tokio::test]
async fn a_trackarr_not_answering_is_unavailable() {
    let silent = trackarr(Fake::silent());
    assert!(matches!(
        silent.torznab().await,
        Err(Failure::Unavailable { .. })
    ));
    assert!(matches!(
        silent.identity().await,
        Err(Failure::Unavailable { .. })
    ));
}

#[tokio::test]
async fn it_answers_while_trackarr_its_database_and_its_cache_are_up() {
    let up = Fake::always(Answer::reply(200, r#"{"status":"healthy","checks":{}}"#));
    assert!(trackarr(up).answers().await);
    for answer in [
        Answer::reply(503, r#"{"status":"unhealthy"}"#),
        Answer::reply(200, r#"{"status":"unhealthy"}"#),
        Answer::reply(200, "not json"),
    ] {
        assert!(!trackarr(Fake::always(answer)).answers().await);
    }
    assert!(!trackarr(Fake::silent()).answers().await);
}

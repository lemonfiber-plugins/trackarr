use std::sync::Arc;

use lemonfiber_adapter_kit::credential::Upstream;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{Failure, Sourcing as _};

use super::testing::{trackarr, AT, KEY, SERVING, SERVING_NONE, TURNED_OFF};
use super::{release_in, Trackarr, KEY as KEY_FIELD, NO_CATEGORY, PAGE, TORZNAB};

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
async fn its_torznab_api_is_handed_on_with_the_operators_key_and_each_category() {
    let fake = Fake::by_route_in_turn(vec![(Method::Get, CAPS, vec![Answer::reply(200, SERVING)])]);
    let api = trackarr(fake.clone()).torznab().await;
    assert_eq!(
        api.map(|api| (api.url, api.api_key, api.categories)).ok(),
        Some((format!("{AT}{TORZNAB}"), KEY.to_owned(), vec![2000, 5000]))
    );
    let asked = fake.requests();
    assert_eq!(asked.len(), 1);
    assert!(asked
        .iter()
        .all(|request| request.url == format!("{AT}{CAPS}?t=caps")));
}

#[tokio::test]
async fn capabilities_naming_no_category_hand_on_nothing_and_say_why() {
    let fake = Fake::by_route_in_turn(vec![(
        Method::Get,
        CAPS,
        vec![Answer::reply(200, SERVING_NONE)],
    )]);
    assert_eq!(detail(trackarr(fake).torznab().await), NO_CATEGORY);
}

#[tokio::test]
async fn capabilities_refused_or_not_answered_are_refused_in_trackarrs_words() {
    for (answer, said) in [
        (
            Answer::reply(200, TURNED_OFF),
            "Trackarr refused its Torznab capabilities: Torznab API is currently disabled",
        ),
        (
            Answer::reply(429, ""),
            "Trackarr answered 429 for its Torznab capabilities",
        ),
    ] {
        let fake = Fake::by_route_in_turn(vec![(Method::Get, CAPS, vec![answer])]);
        assert_eq!(detail(trackarr(fake).torznab().await), said);
    }
}

#[tokio::test]
async fn no_key_held_is_refused_before_trackarr_is_asked() {
    let fake = Fake::silent();
    let unheld = Trackarr::new(
        fake.clone(),
        AT.to_owned(),
        Arc::new(Upstream::in_directory(
            &std::env::temp_dir().join("trackarr-adapter-holds-nothing"),
            KEY_FIELD,
        )),
    );
    assert!(detail(unheld.torznab().await).contains("upstream.json"));
    assert!(fake.requests().is_empty());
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

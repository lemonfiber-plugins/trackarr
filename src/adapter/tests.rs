use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use lemonfiber_contract::adapter::{about_path, ready_path, About};
use lemonfiber_fixtures::http::{Answer, Fake};
use tower::ServiceExt as _;

use super::{about, kit, DIGEST, RELEASE, UPSTREAM};
use crate::trackarr::testing::trackarr;

fn a_key() -> String {
    ('e'..='t').collect()
}

async fn answered(
    fake: &Arc<Fake>,
    method: &str,
    path: &str,
    key: Option<&str>,
) -> (StatusCode, Vec<u8>) {
    let mut request = Request::builder().method(method).uri(path);
    if let Some(key) = key {
        request = request.header(header::AUTHORIZATION, format!("Bearer {key}"));
    }
    let Ok(request) = request.body(Body::from("{}")) else {
        return (StatusCode::IM_A_TEAPOT, Vec::new());
    };
    let Ok(response) = kit(a_key(), Arc::new(trackarr(Arc::clone(fake) as _)))
        .router()
        .oneshot(request)
        .await;
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .map(|bytes| bytes.to_vec())
        .unwrap_or_default();
    (status, bytes)
}

#[test]
fn it_speaks_the_claim_and_source_contracts_and_names_the_release_its_recordings_were_taken_from() {
    let said = about();
    assert_eq!(said.speaks, ["owner.claim@1", "indexer.source@1"]);
    assert_eq!(said.upstream, UPSTREAM);
    assert_eq!(
        said.releases
            .iter()
            .map(|release| (release.version.as_str(), release.digest.as_str()))
            .collect::<Vec<_>>(),
        [(RELEASE, DIGEST)]
    );
}

#[tokio::test]
async fn about_is_answered_under_the_plugin_s_key_and_nothing_without_it() {
    let key = a_key();
    let (status, body) = answered(&Fake::silent(), "GET", &about_path(), Some(&key)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(serde_json::from_slice::<About>(&body).ok(), Some(about()));
    for key in [None, Some("not-the-plugin-s-key")] {
        for (method, path) in [
            ("POST", "/lemonfiber/indexer.source/v1/torznab".to_owned()),
            ("POST", "/lemonfiber/owner.claim/v1/claim".to_owned()),
            ("GET", about_path()),
        ] {
            let fake = Fake::silent();
            assert_eq!(
                answered(&fake, method, &path, key).await.0,
                StatusCode::UNAUTHORIZED
            );
            assert!(fake.requests().is_empty());
        }
    }
}

#[tokio::test]
async fn it_is_ready_while_trackarr_says_it_is_up() {
    let key = a_key();
    let up = Fake::always(Answer::reply(200, r#"{"status":"healthy"}"#));
    assert_eq!(
        answered(&up, "GET", &ready_path(), Some(&key)).await.1,
        b"true"
    );
    assert_eq!(
        answered(&Fake::silent(), "GET", &ready_path(), Some(&key))
            .await
            .1,
        b"false"
    );
}

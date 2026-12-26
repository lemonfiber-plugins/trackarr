//! Trackarr standing in for itself in the tests: its sign-up, sign-in, status and Torznab key
//! as its v1.6.2 source answers them, held in memory. Each request is read for what that
//! source reads of it, its query and body included, and refused as that source refuses it.

use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine as _;
use lemonfiber_ports::http::{Http, Method, Request, Response, Unreachable};
use ring::digest::{digest, SHA256};
use serde_json::{json, Value};

use super::{AT, SERVING};
use crate::trackarr::deriving::{credentials, hex, leading_zero_bits, verifier};
use crate::trackarr::known::COOKIE;

/// The name of the session cookie Trackarr sets.
pub const SESSION: &str = "nuxt-session";

/// What Trackarr's page is served as to anybody.
pub const PAGE: &str =
    r#"<html><script>window.__NUXT__.config={public:{appVersion:"1.6.2"}}</script></html>"#;

/// How many sign-ins Trackarr takes from one address in five minutes, the ones it refuses
/// for being too many counted among them (`server/utils/rateLimit.ts`).
pub const SIGN_INS: usize = 10;

/// One account Trackarr holds.
#[derive(Debug, Clone)]
pub struct Account {
    /// Its name.
    pub name: String,
    /// The salt its verifier was made under.
    pub salt: String,
    /// The verifier its password amounts to under its salt.
    pub verifier: String,
    /// Its panic password, held by the first account only.
    pub panic: Option<String>,
    /// Whether it is Trackarr's administrator.
    pub admin: bool,
    /// Whether it signs in with a second factor.
    pub second_factor: bool,
    /// Its Torznab key, once one was asked for.
    pub key: Option<String>,
}

/// What Trackarr holds.
#[derive(Debug, Default)]
struct Held {
    accounts: Vec<Account>,
    proofs: Vec<String>,
    challenges: Vec<(String, Option<usize>)>,
    sessions: Vec<(String, usize)>,
    failed: Vec<String>,
    sign_ins: usize,
    paused: bool,
    made: u64,
}

/// Trackarr standing in for itself.
#[derive(Debug)]
pub struct Standing {
    bits: u32,
    held: Mutex<Held>,
    asked: Mutex<Vec<Request>>,
    refusing_sign_ups: Option<(u16, &'static str)>,
    capabilities: Mutex<(u16, &'static str)>,
    taken_first: Option<(&'static str, &'static str, bool)>,
}

impl Standing {
    /// A Trackarr holding no account, asking a proof of work of `bits` bits.
    pub fn fresh(bits: u32) -> Arc<Self> {
        Arc::new(Self {
            bits,
            held: Mutex::new(Held::default()),
            asked: Mutex::new(Vec::new()),
            refusing_sign_ups: None,
            capabilities: Mutex::new((200, SERVING)),
            taken_first: None,
        })
    }

    /// A Trackarr holding no account until a sign-up arrives, when `name` with `password`
    /// registers first, its registration then left open where `open` says so.
    pub fn taken_first_by(name: &'static str, password: &'static str, open: bool) -> Arc<Self> {
        Arc::new(Self {
            bits: 0,
            held: Mutex::new(Held::default()),
            asked: Mutex::new(Vec::new()),
            refusing_sign_ups: None,
            capabilities: Mutex::new((200, SERVING)),
            taken_first: Some((name, password, open)),
        })
    }

    /// A Trackarr holding no account that refuses every sign-up with `status` and `message`.
    pub fn refusing_sign_ups(status: u16, message: &'static str) -> Arc<Self> {
        Arc::new(Self {
            bits: 0,
            held: Mutex::new(Held::default()),
            asked: Mutex::new(Vec::new()),
            refusing_sign_ups: Some((status, message)),
            capabilities: Mutex::new((200, SERVING)),
            taken_first: None,
        })
    }

    /// A Trackarr whose first account, its administrator where `admin` says so, is `name`
    /// with `password`, registered with the salt the adapter derives from that password.
    pub fn held_by(name: &str, password: &str, admin: bool) -> Arc<Self> {
        let standing = Self::fresh(0);
        let made = credentials(password);
        standing.holding(name, made.salt, made.verifier, admin);
        standing
    }

    /// A Trackarr whose first account, its administrator where `admin` says so, is `name`
    /// with `password`, registered through its own page, which makes the salt at random.
    pub fn registered_by_its_page(name: &str, password: &str, admin: bool) -> Arc<Self> {
        let standing = Self::fresh(0);
        standing.paged(name, password, admin);
        standing
    }

    /// Give it the account `name` with `password`, as its own page registers one.
    fn paged(&self, name: &str, password: &str, admin: bool) {
        let salt = STANDARD.encode([7_u8; 32]);
        let verified = verifier(password, &salt).unwrap_or_default();
        self.holding(name, salt, verified, admin);
    }

    /// Have sign-ins to every name paused, as Trackarr pauses them after 20 failed ones,
    /// save from a browser presenting the name's mark.
    pub fn pausing_sign_ins(&self) {
        self.with(|held| held.paused = true);
    }

    /// The names each sign-in it refused was counted against, in order.
    pub fn failed_sign_ins(&self) -> Vec<String> {
        self.with(|held| held.failed.clone())
    }

    /// Give it the account `name` registered with `salt` and `verified`.
    fn holding(&self, name: &str, salt: String, verified: String, admin: bool) {
        self.with(|held| {
            held.accounts.push(Account {
                name: name.to_owned(),
                salt,
                verifier: verified,
                panic: None,
                admin,
                second_factor: false,
                key: None,
            });
        });
    }

    /// Have its Torznab capabilities answered with `status` and `body`.
    pub fn answering_capabilities(&self, status: u16, body: &'static str) {
        *self
            .capabilities
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = (status, body);
    }

    /// Have every account it holds sign in with a second factor.
    pub fn asking_a_second_factor(&self) {
        self.with(|held| {
            for account in &mut held.accounts {
                account.second_factor = true;
            }
        });
    }

    /// Have every session it opened revoked, as signing out everywhere does.
    pub fn revoking_sessions(&self) {
        self.with(|held| held.sessions.clear());
    }

    /// Have every account it holds be no administrator.
    pub fn demoting(&self) {
        self.with(|held| {
            for account in &mut held.accounts {
                account.admin = false;
            }
        });
    }

    /// Have it hold no account and no session, as over an emptied database.
    pub fn emptied(&self) {
        self.with(|held| {
            held.accounts.clear();
            held.sessions.clear();
        });
    }

    /// Have the five minutes it counts sign-ins over pass.
    pub fn forgetting_sign_ins(&self) {
        self.with(|held| held.sign_ins = 0);
    }

    /// Every account it holds.
    pub fn accounts(&self) -> Vec<Account> {
        self.with(|held| held.accounts.clone())
    }

    /// Every request it was asked, in order.
    pub fn requests(&self) -> Vec<Request> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The paths it was asked, in order, without their queries.
    pub fn paths(&self) -> Vec<String> {
        self.requests()
            .iter()
            .map(|request| {
                let path = request.url.strip_prefix(AT).unwrap_or(&request.url);
                path.split('?').next().unwrap_or_default().to_owned()
            })
            .collect()
    }

    fn with<T>(&self, change: impl FnOnce(&mut Held) -> T) -> T {
        change(&mut self.held.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn answered(&self, request: &Request) -> Response {
        let Some(path) = request.url.strip_prefix(AT) else {
            return said(404, "Page not found");
        };
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        if request.method == Method::Post
            && request
                .headers
                .iter()
                .all(|(name, value)| !(name == "content-type" && value == "application/json"))
        {
            return said(415, "Only JSON bodies are accepted");
        }
        let body: Value = request
            .body
            .as_deref()
            .and_then(|body| serde_json::from_str(body).ok())
            .unwrap_or(Value::Null);
        match (request.method, path) {
            (Method::Get, "/api/health") => ok(&json!({"status": "healthy"})),
            (Method::Get, "/auth/register") => text(PAGE),
            (Method::Get, "/api/torznab/api") if query == "t=caps" => {
                let (status, body) = *self
                    .capabilities
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                Response {
                    status,
                    ..text(body)
                }
            }
            (Method::Get, "/api/auth/status") => self.status(request),
            (Method::Get, "/api/auth/pow") => self.proof(),
            (Method::Post, "/api/auth/register") => self.registered(&body),
            (Method::Get, "/api/auth/challenge") => self.challenge(query),
            (Method::Post, "/api/auth/login") => self.signed_in(request, &body),
            (Method::Get, "/api/auth/api-key") => self.key(request),
            _ => said(404, "Page not found"),
        }
    }

    fn status(&self, request: &Request) -> Response {
        self.with(|held| {
            let user = session_of(held, request)
                .and_then(|at| held.accounts.get(at))
                .map(|account| json!({"id": "1", "username": account.name, "isAdmin": account.admin}));
            ok(&json!({
                "needsSetup": held.accounts.is_empty(),
                "user": user,
                "registrationOpen": false,
                "inviteEnabled": false,
            }))
        })
    }

    fn proof(&self) -> Response {
        let challenge = self.with(|held| {
            let challenge = made(held);
            held.proofs.push(challenge.clone());
            challenge
        });
        ok(&json!({"challenge": challenge, "difficulty": self.bits}))
    }

    fn registered(&self, body: &Value) -> Response {
        let field = |name: &str| body.get(name).and_then(Value::as_str);
        let sized = |name: &str, least: usize, most: usize| {
            field(name).is_some_and(|value| (least..=most).contains(&value.len()))
        };
        let (Some(name), Some(challenge), Some(nonce), Some(hash)) = (
            field("username"),
            field("powChallenge"),
            field("powNonce"),
            field("powHash"),
        ) else {
            return said(400, "username: Required");
        };
        if !(3..=20).contains(&name.len())
            || !name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
            || !sized("authSalt", 40, 100)
            || !sized("authVerifier", 40, 100)
            || challenge.len() != 64
            || !(1..=32).contains(&nonce.len())
            || hash.len() != 64
            || field("panicPassword").is_some_and(|panic| !(12..=128).contains(&panic.len()))
        {
            return said(400, "a field is not in the shape Trackarr takes");
        }
        let spent = self.with(|held| {
            let before = held.proofs.len();
            held.proofs.retain(|held| held != challenge);
            before != held.proofs.len()
        });
        let computed = digest(&SHA256, format!("{challenge}:{nonce}").as_bytes());
        let hexed = hex(computed.as_ref());
        if !spent || hexed != hash || leading_zero_bits(computed.as_ref()) < self.bits {
            return said(
                400,
                "Invalid or expired proof of work. Please refresh and try again.",
            );
        }
        if let Some((status, message)) = self.refusing_sign_ups {
            return said(status, message);
        }
        let open = self.taken_first.is_some_and(|(other, password, open)| {
            self.paged(other, password, true);
            open
        });
        self.with(|held| {
            let first = held.accounts.is_empty();
            if !first && !open {
                return said(403, "Registration is currently closed");
            }
            if held
                .accounts
                .iter()
                .any(|account| account.name.eq_ignore_ascii_case(name))
            {
                return said(409, "Username already taken");
            }
            if first && field("panicPassword").is_none() {
                return said(400, "Panic password is required for admin account");
            }
            held.accounts.push(Account {
                name: name.to_owned(),
                salt: field("authSalt").unwrap_or_default().to_owned(),
                verifier: field("authVerifier").unwrap_or_default().to_owned(),
                panic: field("panicPassword").filter(|_| first).map(str::to_owned),
                admin: first,
                second_factor: false,
                key: None,
            });
            ok(&json!({
                "success": true,
                "isFirstUser": first,
                "user": {"id": "1", "username": name, "isAdmin": first},
            }))
        })
    }

    fn challenge(&self, query: &str) -> Response {
        let Some(name) = query
            .strip_prefix("username=")
            .filter(|name| !name.is_empty())
        else {
            return said(400, "Username is required");
        };
        self.with(|held| {
            let challenge = made(held);
            let account = held
                .accounts
                .iter()
                .position(|account| account.name == name);
            let salt = account.and_then(|at| held.accounts.get(at)).map_or_else(
                || STANDARD.encode([9_u8; 32]),
                |account| account.salt.clone(),
            );
            held.challenges.push((challenge.clone(), account));
            ok(&json!({"salt": salt, "challenge": challenge}))
        })
    }

    fn signed_in(&self, request: &Request, body: &Value) -> Response {
        let sent = self.with(|held| {
            held.sign_ins += 1;
            held.sign_ins
        });
        if sent > SIGN_INS {
            return said(429, "Too many requests");
        }
        let field = |name: &str| body.get(name).and_then(Value::as_str);
        let (Some(name), Some(challenge)) = (field("username"), field("challenge")) else {
            return said(400, "username: Required");
        };
        let presented = format!("{COOKIE}={}", mark_of(name));
        let known = request.headers.iter().any(|(header, value)| {
            header == "cookie" && value.split("; ").any(|cookie| cookie == presented)
        });
        if self.with(|held| held.paused) && !known {
            return said(
                429,
                "Too many failed attempts for this account, try again later",
            );
        }
        let Some(verified) = field("verifier") else {
            return said(400, "The login form was updated: please reload the page");
        };
        self.with(|held| {
            let Some(at) = held
                .challenges
                .iter()
                .position(|(held, _)| held == challenge)
            else {
                return said(401, "Invalid or expired challenge");
            };
            let (_, account) = held.challenges.remove(at);
            let Some((at, account)) = account
                .and_then(|at| held.accounts.get(at).map(|account| (at, account.clone())))
                .filter(|(_, account)| account.name == name && account.verifier == verified)
            else {
                held.failed.push(name.to_owned());
                return said(401, "Invalid credentials");
            };
            if account.second_factor {
                return Response {
                    status: 401,
                    headers: Vec::new(),
                    body: json!({
                        "statusCode": 401,
                        "message": "Two-factor code required",
                        "data": {"twoFactor": "required"},
                    })
                    .to_string(),
                };
            }
            let token = made(held);
            held.sessions.push((token.clone(), at));
            Response {
                status: 200,
                headers: vec![
                    (
                        "set-cookie".to_owned(),
                        format!("{SESSION}={token}; Max-Age=604800; Path=/; HttpOnly; Secure; SameSite=Lax"),
                    ),
                    (
                        "set-cookie".to_owned(),
                        format!(
                            "{COOKIE}={}; Max-Age=31536000; Path=/api/auth; HttpOnly; Secure; SameSite=Lax",
                            mark_of(&account.name)
                        ),
                    ),
                ],
                body: json!({
                    "success": true,
                    "user": {"id": "1", "username": account.name, "isAdmin": account.admin},
                })
                .to_string(),
            }
        })
    }

    fn key(&self, request: &Request) -> Response {
        self.with(|held| {
            let Some(at) = session_of(held, request) else {
                return said(401, "Unauthorized");
            };
            let made = format!("tk_{}", made(held).get(..40).unwrap_or_default());
            let key = held
                .accounts
                .get_mut(at)
                .map(|account| account.key.get_or_insert(made).clone());
            ok(&json!({"apiKey": key}))
        })
    }
}

#[async_trait]
impl Http for Standing {
    async fn send(&self, request: &Request) -> Result<Response, Unreachable> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(request.clone());
        Ok(self.answered(request))
    }
}

/// The account `held` holds the session `request` carries for.
fn session_of(held: &Held, request: &Request) -> Option<usize> {
    let (_, cookies) = request.headers.iter().find(|(name, _)| name == "cookie")?;
    held.sessions
        .iter()
        .find(|(token, _)| {
            cookies
                .split("; ")
                .any(|cookie| cookie == format!("{SESSION}={token}"))
        })
        .map(|(_, at)| *at)
}

/// The mark Trackarr sets on a browser that signed in to `name`: an HMAC of the name in
/// unpadded base64url (`server/utils/knownDevice.ts`), here a digest of it.
pub fn mark_of(name: &str) -> String {
    URL_SAFE_NO_PAD.encode(digest(
        &SHA256,
        format!("known-device:{}", name.to_lowercase()).as_bytes(),
    ))
}

/// A fresh 32 bytes in hexadecimal, as Trackarr makes a challenge.
fn made(held: &mut Held) -> String {
    held.made += 1;
    hex(digest(&SHA256, &held.made.to_be_bytes()).as_ref())
}

/// `value`, answered `200` as JSON.
fn ok(value: &Value) -> Response {
    Response {
        status: 200,
        headers: vec![("content-type".to_owned(), "application/json".to_owned())],
        body: value.to_string(),
    }
}

/// `body`, answered `200` as text.
fn text(body: &str) -> Response {
    Response {
        status: 200,
        headers: Vec::new(),
        body: body.to_owned(),
    }
}

/// A refusal with `status` saying `message`, as Trackarr's errors are written.
pub fn said(status: u16, message: &str) -> Response {
    Response {
        status,
        headers: vec![("content-type".to_owned(), "application/json".to_owned())],
        body: json!({"statusCode": status, "message": message}).to_string(),
    }
}

#[cfg(test)]
mod tests;

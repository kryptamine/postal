//! A Provider's token endpoint inside the test process, over plain HTTP on
//! `127.0.0.1:0`: Google's by default.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::{Arc, Mutex, OnceLock},
    thread,
};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

use super::{
    fake_imap::{ACCESS_TOKEN, EMAIL},
    query::{self, Form},
};

/// The authorization code the consent hands back.
pub const CODE: &str = "4/0AfakeAuthorizationCode";
pub const REFRESH_TOKEN: &str = "1//fakeRefreshToken";
/// The refresh token a rotating refresh hands back in place of the old one.
pub const ROTATED_TOKEN: &str = "M.fakeRotatedRefreshToken";
const MAIL_SCOPE: &str = "https://mail.google.com/";

struct Grants {
    scope: String,
    /// Seconds, as each access token is granted.
    expires_in: u64,
    /// The refresh token is refused with `invalid_grant`.
    revoked: bool,
    /// Every request is answered `temporarily_unavailable`.
    down: bool,
    /// Each refresh hands back `ROTATED_TOKEN`, as Microsoft does.
    rotating: bool,
    /// The payload of the ID token.
    claims: String,
    requests: Vec<Form>,
    /// Each token posted to `/revoke`, in order.
    revocations: Vec<String>,
}

pub struct FakeOAuth {
    pub port: u16,
    grants: Arc<Mutex<Grants>>,
}

/// One endpoint for the whole test binary, for a test that only needs to sign in.
pub fn shared() -> &'static FakeOAuth {
    static SHARED: OnceLock<FakeOAuth> = OnceLock::new();
    SHARED.get_or_init(FakeOAuth::start)
}

impl FakeOAuth {
    pub fn start() -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let grants = Arc::new(Mutex::new(Grants {
            scope: format!("{MAIL_SCOPE} openid https://www.googleapis.com/auth/userinfo.email"),
            expires_in: 3599,
            revoked: false,
            down: false,
            rotating: false,
            claims: format!(r#"{{"email":"{EMAIL}","email_verified":true}}"#),
            requests: Vec::new(),
            revocations: Vec::new(),
        }));
        let served = Arc::clone(&grants);
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { return };
                answer(stream, &served);
            }
        });

        Self { port, grants }
    }

    /// Where every endpoint is served, as `[oauth] server` names it.
    pub fn server(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// The `[oauth]` table that points Postal at this endpoint.
    pub fn config(&self) -> String {
        format!("\n[oauth]\nserver = \"{}\"\n", self.server())
    }

    /// The scopes the next grants say the user agreed to.
    pub fn grant_scope(&self, scope: &str) {
        scope.clone_into(&mut self.grants.lock().unwrap().scope);
    }

    pub fn expire_in(&self, seconds: u64) {
        self.grants.lock().unwrap().expires_in = seconds;
    }

    pub fn rotate(&self) {
        self.grants.lock().unwrap().rotating = true;
    }

    /// The ID token's payload, as JSON.
    pub fn claims(&self, json: &str) {
        json.clone_into(&mut self.grants.lock().unwrap().claims);
    }

    pub fn revoke(&self) {
        self.grants.lock().unwrap().revoked = true;
    }

    /// Answers as a Provider whose token service is down, until `up`.
    pub fn down(&self) {
        self.grants.lock().unwrap().down = true;
    }

    pub fn up(&self) {
        self.grants.lock().unwrap().down = false;
    }

    /// Each form posted to the token endpoint, in order.
    pub fn requests(&self) -> Vec<Form> {
        self.grants.lock().unwrap().requests.clone()
    }

    /// Each token posted to the revocation endpoint, in order.
    pub fn revocations(&self) -> Vec<String> {
        self.grants.lock().unwrap().revocations.clone()
    }
}

fn answer(stream: TcpStream, grants: &Mutex<Grants>) {
    let mut reader = BufReader::new(stream);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
        return;
    }

    let mut length = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }

        let line = line.trim_end();
        if line.is_empty() {
            break;
        }

        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap();
        }
    }

    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    let form = query::parse(std::str::from_utf8(&body).unwrap());
    let (status, json) = if request_line.starts_with("POST /revoke ") {
        revoke(&form, grants)
    } else {
        let answer = grant(&form, grants);
        grants.lock().unwrap().requests.push(form);
        answer
    };

    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json}",
        json.len()
    );
    reader.into_inner().write_all(response.as_bytes()).ok();
}

fn grant(form: &Form, grants: &Mutex<Grants>) -> (&'static str, String) {
    let (scope, expires_in, revoked, rotating, claims) = {
        let grants = grants.lock().unwrap();
        if grants.down {
            let json = r#"{"error":"temporarily_unavailable"}"#;
            return ("503 Service Unavailable", json.to_owned());
        }

        (
            grants.scope.clone(),
            grants.expires_in,
            grants.revoked,
            grants.rotating,
            grants.claims.clone(),
        )
    };

    let field = |name: &str| form.get(name).map(String::as_str);
    match field("grant_type") {
        Some("authorization_code") if field("code") == Some(CODE) => {
            let id_token = id_token(&claims);
            (
                "200 OK",
                format!(
                    r#"{{"access_token":"{ACCESS_TOKEN}","expires_in":{expires_in},"refresh_token":"{REFRESH_TOKEN}","scope":"{scope}","token_type":"Bearer","id_token":"{id_token}"}}"#
                ),
            )
        }
        Some("refresh_token")
            if !revoked
                && matches!(field("refresh_token"), Some(REFRESH_TOKEN | ROTATED_TOKEN)) =>
        {
            let rotated = if rotating {
                format!(r#","refresh_token":"{ROTATED_TOKEN}""#)
            } else {
                String::new()
            };
            (
                "200 OK",
                format!(
                    r#"{{"access_token":"{ACCESS_TOKEN}","expires_in":{expires_in},"scope":"{scope}","token_type":"Bearer"{rotated}}}"#
                ),
            )
        }
        _ => (
            "400 Bad Request",
            r#"{"error":"invalid_grant","error_description":"Bad Request"}"#.to_owned(),
        ),
    }
}

/// Google answers a revocation with `{}`; down, or without a token, 503.
fn revoke(form: &Form, grants: &Mutex<Grants>) -> (&'static str, String) {
    let mut grants = grants.lock().unwrap();
    let Some(token) = form.get("token").filter(|_| !grants.down) else {
        drop(grants);
        return ("503 Service Unavailable", "{}".to_owned());
    };

    grants.revocations.push(token.clone());
    drop(grants);
    ("200 OK", "{}".to_owned())
}

/// An unsigned JWT: Postal takes it straight from the token endpoint over
/// TLS, so it reads the claims without checking a signature.
fn id_token(claims: &str) -> String {
    let part = |json: &str| URL_SAFE_NO_PAD.encode(json);
    format!(
        "{}.{}.{}",
        part(r#"{"alg":"RS256","typ":"JWT"}"#),
        part(claims),
        part("signature")
    )
}

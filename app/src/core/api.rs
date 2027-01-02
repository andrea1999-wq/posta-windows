//! Requests to one's own server. Always off the window's thread (see `App::run` in `window/app/mod.rs`).
use crate::{
    language, net,
    store::Store,
    way::{self, Way},
};
use reqwest::{Client, Method, Response, multipart::Form};
use serde_json::Value;
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// The sign-in is no longer valid.
    GoneOut,
    /// The server explains why. `expired`: the message is no longer where it was; `code`: the second-step code is needed.
    Server {
        caption: String,
        status: u16,
        expired: bool,
        code: bool,
    },
    Slow,
    Unreachable,
    Certificate,
}
impl Error {
    /// Nobody answers, or only the proxy in front of the server does (it's restarting).
    pub fn unreachable(&self) -> bool {
        matches!(self, Error::Unreachable | Error::Slow)
            || matches!(self, Error::Server { status: 502..=504, caption, .. } if caption.is_empty())
    }
    pub fn explain(&self) -> String {
        match self {
            Error::GoneOut => tr!("Il server non ha confermato l'accesso. Riprova."),
            Error::Server { caption, .. } if !caption.is_empty() => caption.clone(),
            Error::Server { status: 502..=504, .. } => tr!("Il server non risponde. Riprova fra poco."),
            Error::Server { status, .. } => format!("HTTP {status}"),
            Error::Slow => tr!("Il server ci sta mettendo troppo. Riprova."),
            Error::Unreachable if way::in_use() => {
                tr!("Il server non risponde. Controlla la rete e il proxy, in Impostazioni, Questo computer.")
            }
            Error::Unreachable => {
                tr!("Il server non risponde. Controlla l'indirizzo e, se serve, che la VPN sia accesa.")
            }
            Error::Certificate => tr!("Il certificato del server non è quello confermato: collegamento bloccato"),
        }
    }
}
pub type Outcome<T> = Result<T, Error>;

pub enum Body {
    Nothing,
    Json(Value),
    FormBody(Form),
    Byte(Vec<u8>),
}
pub struct Api {
    pub store: Arc<Store>,
    client: Mutex<Option<((Option<String>, Way), Client)>>,
}

/// For an address.
pub fn escape(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
pub fn agent() -> String {
    format!(
        "{} PostaApp/{}",
        if cfg!(windows) { "Windows NT 10.0; Win64; x64" } else { "X11; Linux x86_64" },
        env!("CARGO_PKG_VERSION")
    )
}
/// Our cookie among those given, if there is one and it isn't empty.
fn cookie<'a>(l: impl Iterator<Item = &'a str>) -> Option<String> {
    l.filter_map(|s| s.split(';').next())
        .map(str::trim)
        .find(|s| s.split_once('=').is_some_and(|(n, v)| (n == "__Host-posta" || n == "posta") && !v.is_empty()))
        .map(Into::into)
}

impl Api {
    pub fn new(store: Arc<Store>) -> Self {
        Api { store, client: Mutex::new(None) }
    }
    /// One per confirmed key and way to get there: connections are used again.
    async fn client(&self, u: &reqwest::Url) -> Outcome<Client> {
        let k = (self.store.load().key, self.store.way().to_use(&u.join("/").expect("radice")).await);
        let mut c = self.client.lock().unwrap();
        if let Some((_, h)) = c.as_ref().filter(|x| x.0 == k) {
            return Ok(h.clone());
        }
        let h = net::client(k.0.as_deref(), &k.1).map_err(|_| Error::Certificate)?.0;
        *c = Some((k, h.clone()));
        Ok(h)
    }
    pub async fn open(&self, method: &str, route: &str, body: Body, time_of: u64) -> Outcome<Response> {
        let u = self.store.load().url().and_then(|u| u.join(route).ok()).ok_or(Error::GoneOut)?;
        let token = self.store.sign_in();
        let mut r = self
            .client(&u)
            .await?
            .request(Method::from_bytes(method.as_bytes()).expect("metodo"), u)
            .timeout(Duration::from_secs(time_of))
            .header("x-posta", "1")
            .header("x-lingua", language::current())
            .header("user-agent", agent());
        if let Some(g) = &token {
            r = r.header("cookie", g)
        }
        r = match body {
            Body::Nothing => r,
            Body::Json(v) => r.header("content-type", "application/json").body(v.to_string()),
            Body::FormBody(f) => r.multipart(f),
            Body::Byte(b) => r.header("content-type", "application/octet-stream").body(b),
        };
        let r = r.send().await.map_err(|e| {
            if e.is_timeout() {
                Error::Slow
            } else if certificate_kind(&e) {
                Error::Certificate
            } else {
                Error::Unreachable
            }
        })?;
        // Only from our server: redirects aren't followed.
        if let Some(b) = cookie(r.headers().get_all("set-cookie").iter().filter_map(|v| v.to_str().ok())) {
            self.store.set_sign_in(Some(b))
        }
        let status = r.status().as_u16();
        if (200..300).contains(&status) {
            return Ok(r);
        }
        if status == 401 && route.trim_start_matches('/').starts_with("api/") {
            if let Some(g) = token {
                self.store.expired(&g)
            }
            return Err(Error::GoneOut);
        }
        let v: Value = r.text().await.ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        Err(Error::Server {
            caption: v["error"].as_str().unwrap_or("").into(),
            status,
            expired: v["stale"] == true,
            code: v["totpRequired"] == true,
        })
    }
    async fn json(&self, method: &str, route: &str, body: Body, time_of: u64) -> Outcome<Value> {
        let t = self
            .open(method, route, body, time_of)
            .await?
            .text()
            .await
            .map_err(|e| if e.is_timeout() { Error::Slow } else { Error::Unreachable })?;
        Ok(serde_json::from_str(&t).unwrap_or_default())
    }
    pub async fn load(&self, route: &str) -> Outcome<Value> {
        self.json("GET", route, Body::Nothing, 60).await
    }
    pub async fn submit(&self, method: &str, route: &str, v: Value) -> Outcome<Value> {
        self.json(method, route, if v.is_null() { Body::Nothing } else { Body::Json(v) }, 95).await
    }
    pub async fn form(&self, route: &str, f: Form) -> Outcome<Value> {
        self.json("POST", route, Body::FormBody(f), 300).await
    }
    pub async fn bytes(&self, route: &str) -> Outcome<Vec<u8>> {
        self.open("GET", route, Body::Nothing, 300)
            .await?
            .bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|_| Error::Unreachable)
    }
}
fn certificate_kind(e: &reqwest::Error) -> bool {
    let mut x: Option<&dyn std::error::Error> = Some(e);
    while let Some(y) = x {
        if y.to_string().contains("certificate") {
            return true;
        }
        x = y.source()
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn addresses_and_cookies() {
        assert_eq!(escape("da: è&/"), "da%3A%20%C3%A8%26%2F");
        assert_eq!(
            cookie(["altro=1", "__Host-posta=abc; Path=/; Secure"].into_iter()).as_deref(),
            Some("__Host-posta=abc")
        );
        assert!(cookie(["__Host-posta=; Max-Age=0", "nonposta=1"].into_iter()).is_none());
    }
    #[test]
    fn when_the_server_is_missing() {
        let e = |status, caption: &str| Error::Server { caption: caption.into(), status, expired: false, code: false };
        assert!(
            e(502, "").unreachable()
                && !e(502, "La casella non risponde").unreachable()
                && !e(500, "").unreachable()
                && Error::Slow.unreachable()
                && !Error::GoneOut.unreachable()
        );
        assert_eq!(e(400, "Perché").explain(), "Perché");
    }
}

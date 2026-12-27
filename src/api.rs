//! Requests to one's own server. Always off the window's thread (see `compiti.rs`).
use crate::{dati::Dati, lingua, rete};
use reqwest::{Client, Method, Response, multipart::Form};
use serde_json::Value;
use std::{sync::{Arc, Mutex}, time::Duration};

#[derive(Debug, Clone, PartialEq)]
pub enum Errore {
    /// The sign-in is no longer valid.
    Uscito,
    /// The server explains why. `scaduto`: the message is no longer where it was; `codice`: the second-step code is needed.
    Server { testo: String, stato: u16, scaduto: bool, codice: bool },
    Lento, Irraggiungibile, Certificato,
}
impl Errore {
    /// Nobody answers, or only the proxy in front of the server does (it's restarting).
    pub fn irraggiungibile(&self) -> bool { matches!(self, Errore::Irraggiungibile | Errore::Lento) || matches!(self, Errore::Server { stato: 502..=504, testo, .. } if testo.is_empty()) }
    pub fn spiega(&self) -> String {
        match self {
            Errore::Uscito => tr!("Il server non ha confermato l'accesso. Riprova."),
            Errore::Server { testo, .. } if !testo.is_empty() => testo.clone(),
            Errore::Server { stato: 502..=504, .. } => tr!("Il server non risponde. Riprova fra poco."),
            Errore::Server { stato, .. } => format!("HTTP {stato}"),
            Errore::Lento => tr!("Il server ci sta mettendo troppo. Riprova."),
            Errore::Irraggiungibile => tr!("Il server non risponde. Controlla l'indirizzo e, se serve, che la VPN sia accesa."),
            Errore::Certificato => tr!("Il certificato del server non è quello confermato: collegamento bloccato"),
        }
    }
}
pub type Esito<T> = Result<T, Errore>;

pub enum Corpo { Niente, Json(Value), Modulo(Form), Byte(Vec<u8>) }
pub struct Api { pub dati: Arc<Dati>, client: Mutex<Option<(Option<String>, Client)>> }

/// For an address.
pub fn q(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
pub fn agente() -> String { format!("{} PostaApp/{} PostaPC", if cfg!(windows) { "Windows NT 10.0; Win64; x64" } else { "X11; Linux x86_64" }, env!("CARGO_PKG_VERSION")) }
/// Our cookie among those given, if there is one and it isn't empty.
fn biscotto<'a>(l: impl Iterator<Item = &'a str>) -> Option<String> {
    l.filter_map(|s| s.split(';').next()).map(str::trim).find(|s| s.split_once('=').is_some_and(|(n, v)| (n == "__Host-posta" || n == "posta") && !v.is_empty())).map(Into::into)
}

impl Api {
    pub fn nuova(dati: Arc<Dati>) -> Self { Api { dati, client: Mutex::new(None) } }
    /// One per confirmed key: connections are used again.
    fn client(&self) -> Esito<Client> {
        let k = self.dati.leggi().chiave;
        let mut c = self.client.lock().unwrap();
        if let Some((_, h)) = c.as_ref().filter(|x| x.0 == k) { return Ok(h.clone()) }
        let h = rete::client(k.as_deref()).map_err(|_| Errore::Certificato)?.0;
        *c = Some((k, h.clone()));
        Ok(h)
    }
    pub async fn apri(&self, metodo: &str, percorso: &str, corpo: Corpo, tempo: u64) -> Esito<Response> {
        let u = self.dati.leggi().url().and_then(|u| u.join(percorso).ok()).ok_or(Errore::Uscito)?;
        let gettone = self.dati.accesso();
        let mut r = self.client()?.request(Method::from_bytes(metodo.as_bytes()).expect("metodo"), u).timeout(Duration::from_secs(tempo))
            .header("x-posta", "1").header("x-lingua", lingua::adesso()).header("user-agent", agente());
        if let Some(g) = &gettone { r = r.header("cookie", g) }
        r = match corpo {
            Corpo::Niente => r,
            Corpo::Json(v) => r.header("content-type", "application/json").body(v.to_string()),
            Corpo::Modulo(f) => r.multipart(f),
            Corpo::Byte(b) => r.header("content-type", "application/octet-stream").body(b),
        };
        let r = r.send().await.map_err(|e| if e.is_timeout() { Errore::Lento } else if di_certificato(&e) { Errore::Certificato } else { Errore::Irraggiungibile })?;
        // Only from our server: redirects aren't followed.
        if let Some(b) = biscotto(r.headers().get_all("set-cookie").iter().filter_map(|v| v.to_str().ok())) { self.dati.entra(Some(b)) }
        let stato = r.status().as_u16();
        if (200..300).contains(&stato) { return Ok(r) }
        if stato == 401 && percorso.trim_start_matches('/').starts_with("api/") { if let Some(g) = gettone { self.dati.scaduto(&g) } return Err(Errore::Uscito) }
        let v: Value = r.text().await.ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        Err(Errore::Server { testo: v["error"].as_str().unwrap_or("").into(), stato, scaduto: v["stale"] == true, codice: v["totpRequired"] == true })
    }
    async fn json(&self, metodo: &str, percorso: &str, corpo: Corpo, tempo: u64) -> Esito<Value> {
        let t = self.apri(metodo, percorso, corpo, tempo).await?.text().await.map_err(|e| if e.is_timeout() { Errore::Lento } else { Errore::Irraggiungibile })?;
        Ok(serde_json::from_str(&t).unwrap_or_default())
    }
    pub async fn leggi(&self, percorso: &str) -> Esito<Value> { self.json("GET", percorso, Corpo::Niente, 60).await }
    pub async fn manda(&self, metodo: &str, percorso: &str, v: Value) -> Esito<Value> { self.json(metodo, percorso, if v.is_null() { Corpo::Niente } else { Corpo::Json(v) }, 95).await }
    pub async fn modulo(&self, percorso: &str, f: Form) -> Esito<Value> { self.json("POST", percorso, Corpo::Modulo(f), 300).await }
    pub async fn byte(&self, percorso: &str) -> Esito<Vec<u8>> { self.apri("GET", percorso, Corpo::Niente, 300).await?.bytes().await.map(|b| b.to_vec()).map_err(|_| Errore::Irraggiungibile) }
}
fn di_certificato(e: &reqwest::Error) -> bool {
    let mut x: Option<&dyn std::error::Error> = Some(e);
    while let Some(y) = x { if y.to_string().contains("certificate") { return true } x = y.source() }
    false
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn indirizzi_e_biscotti() {
        assert_eq!(q("da: è&/"), "da%3A%20%C3%A8%26%2F");
        assert_eq!(biscotto(["altro=1", "__Host-posta=abc; Path=/; Secure"].into_iter()).as_deref(), Some("__Host-posta=abc"));
        assert!(biscotto(["__Host-posta=; Max-Age=0", "nonposta=1"].into_iter()).is_none());
    }
    #[test]
    fn quando_il_server_non_c_e() {
        let e = |stato, testo: &str| Errore::Server { testo: testo.into(), stato, scaduto: false, codice: false };
        assert!(e(502, "").irraggiungibile() && !e(502, "La casella non risponde").irraggiungibile() && !e(500, "").irraggiungibile() && Errore::Lento.irraggiungibile() && !Errore::Uscito.irraggiungibile());
        assert_eq!(e(400, "Perché").spiega(), "Perché");
    }
}

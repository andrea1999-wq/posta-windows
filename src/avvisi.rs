//! The open line to the server: it says when something changes, so the list is always up to date, and brings the
//! notifications of new mail. It uses the same sign-in as the window.
use crate::{api::{Corpo, Errore}, app::{App, poi}, notifiche};
use futures_util::StreamExt;
use std::{rc::Rc, sync::LazyLock, time::Duration};
use tokio::{sync::Notify, time::{sleep, timeout}};

/// The server gives a sign of life every 55 seconds.
const SILENZIO: Duration = Duration::from_secs(130);
/// Read or moved elsewhere doesn't always make a notification: now and then one looks.
const OGNI: Duration = Duration::from_secs(120);
static SVEGLIA: LazyLock<Notify> = LazyLock::new(Notify::new);
/// Signed in just now: connect at once.
pub fn sveglia() { SVEGLIA.notify_one() }

/// "text/event-stream": gives the complete events and leaves the last, half one in `resto`.
pub fn eventi(resto: &mut Vec<u8>, pezzo: &[u8]) -> Vec<(String, String)> {
    resto.extend_from_slice(pezzo);
    let mut out = vec![];
    while let Some(i) = resto.windows(2).position(|w| w == b"\n\n") {
        let blocco: Vec<u8> = resto.drain(..i + 2).collect();
        let (mut nome, mut dati) = (String::new(), String::new());
        for r in String::from_utf8_lossy(&blocco).lines() {
            if let Some(x) = r.strip_prefix("event:") { nome = x.trim().into() }
            if let Some(x) = r.strip_prefix("data:") { dati.push_str(x.strip_prefix(' ').unwrap_or(x)) }
        }
        if !nome.is_empty() { out.push((nome, dati)) }
    }
    if resto.len() > 256 * 1024 { resto.clear() }
    out
}
enum Fine { SenzaAccesso, Caduto }

pub fn gira(a: &Rc<App>) {
    let (api, dati) = (a.api.clone(), a.dati.clone());
    a.rt.spawn(async move { loop { sleep(OGNI).await; poi(|a| a.rinfresca()) } });
    a.rt.spawn(async move {
        let mut attesa = 2;
        loop {
            let ascolta = async {
                let c = dati.leggi();
                if dati.accesso().is_none() { return Fine::SenzaAccesso }
                let via = if c.ultimo > 0 { format!("api/notifications?da={}", c.ultimo) } else { "api/notifications".into() };
                let r = match api.apri("GET", &via, Corpo::Niente, 7 * 86400).await { Ok(r) => r, Err(Errore::Uscito) => return Fine::SenzaAccesso, Err(_) => return Fine::Caduto };
                let (mut flusso, mut resto) = (r.bytes_stream(), vec![]);
                while let Ok(Some(Ok(p))) = timeout(SILENZIO, flusso.next()).await {
                    for (nome, testo) in eventi(&mut resto, &p) {
                        attesa = 2;
                        if nome == "pronto" && dati.leggi().ultimo == 0 && let Ok(n) = testo.parse() { dati.cambia(|c| c.ultimo = n) }
                        if nome != "avviso" { continue }
                        let Ok(v) = serde_json::from_str::<serde_json::Value>(&testo) else { continue };
                        // Written down before showing it: better to lose one in a crash than to repeat it forever.
                        if let Some(n) = v["id"].as_i64() { dati.cambia(|c| c.ultimo = n) }
                        let d = &v["data"];
                        if d["type"] == "clear" { for t in d["tags"].as_array().into_iter().flatten().filter_map(|t| t.as_str()) { notifiche::togli(t) } }
                        else if dati.leggi().avvisi { notifiche::mostra(d["title"].as_str().unwrap_or(&tr!("Nuova posta")), d["body"].as_str().unwrap_or(""), d["tag"].as_str().unwrap_or(""), d["url"].as_str().unwrap_or("/")) }
                        poi(|a| a.rinfresca());
                    }
                }
                Fine::Caduto
            };
            let fine = tokio::select! { f = ascolta => f, _ = SVEGLIA.notified() => { attesa = 2; continue } };
            let fra = match fine { Fine::SenzaAccesso => 60, Fine::Caduto => { attesa = (attesa * 2).min(120); attesa } };
            tokio::select! { _ = sleep(Duration::from_secs(fra)) => {}, _ = SVEGLIA.notified() => {} }
        }
    });
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn eventi_a_pezzi() {
        let mut r = vec![];
        assert!(eventi(&mut r, b":\n\nevent: pron").is_empty());
        assert_eq!(eventi(&mut r, b"to\ndata: 5\n\nevent: avviso\ndata: {\"a\":\"\xc3").len(), 1);
        assert_eq!(eventi(&mut r, b"\xa8\"}\n\n"), [("avviso".to_string(), "{\"a\":\"è\"}".to_string())]);
        assert!(r.is_empty());
    }
}

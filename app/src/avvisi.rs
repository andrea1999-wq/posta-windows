//! Resta collegato al server e mostra gli avvisi di posta nuova. Usa la stessa sessione della finestra:
//! uscendo, o chiudendo la sessione da un altro dispositivo, si ferma anche questo.
use crate::{Stato, notifiche, rete};
use futures_util::StreamExt;
use std::{sync::Arc, time::Duration};
use tauri::{AppHandle, Manager};
use tokio::time::{sleep, timeout};

/// Il server manda un segno di vita ogni 55 secondi.
const SILENZIO: Duration = Duration::from_secs(130);

enum Fine { SenzaAccesso, Caduto }

/// I cookie della finestra, nome e valore. Fuori dal filo principale: su Windows lì si bloccherebbe.
pub async fn biscotti(h: &AppHandle, u: &tauri::Url) -> Option<Vec<(String, String)>> {
    let (w, u) = (h.get_webview_window("posta")?, u.clone());
    let l = tauri::async_runtime::spawn_blocking(move || w.cookies_for_url(u)).await.ok()?.ok()?;
    Some(l.iter().map(|c| (c.name().to_string(), c.value().to_string())).collect())
}

/// Eventi "text/event-stream": restituisce quelli completi e lascia in `resto` l'ultimo a metà.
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

async fn ascolta(h: &AppHandle, s: &Stato, attesa: &mut u64) -> Fine {
    let c = s.leggi();
    let Some(u) = c.url() else { return Fine::SenzaAccesso };
    // Il cookie della sessione.
    let b = biscotti(h, &u).await.unwrap_or_default().iter().filter(|(n, _)| n.ends_with("posta")).map(|(n, v)| format!("{n}={v}")).collect::<Vec<_>>().join("; ");
    if b.is_empty() { return Fine::SenzaAccesso }
    let Ok((http, _)) = rete::client(c.chiave.as_deref()) else { return Fine::Caduto };
    let mut via = u.join("api/notifications").unwrap();
    if c.ultimo > 0 { via.set_query(Some(&format!("da={}", c.ultimo))) }
    let r = match timeout(Duration::from_secs(30), http.get(via).header("cookie", b).header("x-posta", "1").header("user-agent", crate::agente()).send()).await { Ok(Ok(r)) => r, _ => return Fine::Caduto };
    match r.status().as_u16() { 200 => {}, 401 => return Fine::SenzaAccesso, _ => return Fine::Caduto }
    let (mut flusso, mut resto) = (r.bytes_stream(), vec![]);
    while let Ok(Some(Ok(p))) = timeout(SILENZIO, flusso.next()).await {
        for (nome, dati) in eventi(&mut resto, &p) {
            *attesa = 2;
            if nome == "pronto" && s.leggi().ultimo == 0 && let Ok(n) = dati.parse() { s.cambia(|c| c.ultimo = n) }
            if nome != "avviso" { continue }
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&dati) else { continue };
            // Si segna prima di mostrarlo: meglio perderne uno in un guasto che ripeterlo all'infinito.
            if let Some(n) = v["id"].as_i64() { s.cambia(|c| c.ultimo = n) }
            let d = &v["data"];
            if let Some(n) = d["badge"].as_u64() { crate::da_leggere(h, n) }
            if d["type"] == "clear" { for t in d["tags"].as_array().into_iter().flatten().filter_map(|t| t.as_str()) { notifiche::togli(t) } }
            else { notifiche::mostra(h, d["title"].as_str().unwrap_or(&tr!("Nuova posta")), d["body"].as_str().unwrap_or(""), d["tag"].as_str().unwrap_or(""), d["url"].as_str().unwrap_or("/")) }
        }
    }
    Fine::Caduto
}

pub async fn gira(h: AppHandle, s: Arc<Stato>) {
    let mut attesa = 2;
    loop {
        if !s.leggi().avvisi { s.sveglia.notified().await; continue }
        // Una modifica alle impostazioni interrompe subito il collegamento in corso.
        let fine = tokio::select! { f = ascolta(&h, &s, &mut attesa) => f, _ = s.sveglia.notified() => { attesa = 2; continue } };
        let fra = match fine { Fine::SenzaAccesso => 10, Fine::Caduto => { attesa = (attesa * 2).min(120); attesa } };
        tokio::select! { _ = sleep(Duration::from_secs(fra)) => {}, _ = s.sveglia.notified() => {} }
    }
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

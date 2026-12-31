//! The open line to the server: it says when something changes, so the list is always up to date, and brings the
//! notifications of new mail. It uses the same sign-in as the window.
use crate::{
    api::{Body, Error},
    app::{App, then},
    popups,
};
use futures_util::StreamExt;
use std::{rc::Rc, sync::LazyLock, time::Duration};
use tokio::{
    sync::Notify,
    time::{sleep, timeout},
};

/// The server gives a sign of life every 55 seconds.
const SILENCE: Duration = Duration::from_secs(130);
/// Read or moved elsewhere doesn't always make a notification: now and then one looks.
const EVERY: Duration = Duration::from_secs(120);
static WAKE: LazyLock<Notify> = LazyLock::new(Notify::new);
/// Signed in just now: connect at once.
pub fn wake() {
    WAKE.notify_one()
}

/// "text/event-stream": gives the complete events and leaves the last, half one in `remainder`.
pub fn events(remainder: &mut Vec<u8>, piece: &[u8]) -> Vec<(String, String)> {
    remainder.extend_from_slice(piece);
    let mut out = vec![];
    while let Some(i) = remainder.windows(2).position(|w| w == b"\n\n") {
        let lock: Vec<u8> = remainder.drain(..i + 2).collect();
        let (mut label, mut store) = (String::new(), String::new());
        for r in String::from_utf8_lossy(&lock).lines() {
            if let Some(x) = r.strip_prefix("event:") {
                label = x.trim().into()
            }
            if let Some(x) = r.strip_prefix("data:") {
                store.push_str(x.strip_prefix(' ').unwrap_or(x))
            }
        }
        if !label.is_empty() {
            out.push((label, store))
        }
    }
    if remainder.len() > 256 * 1024 {
        remainder.clear()
    }
    out
}
/// From the latest one seen; those of the appointments only if they're wanted here. An older server ignores that.
fn address(latest: i64, calendar: bool) -> String {
    let l: Vec<String> = [(latest > 0).then(|| format!("da={latest}")), calendar.then(|| "appuntamenti=1".into())]
        .into_iter()
        .flatten()
        .collect();
    format!("api/notifications{}{}", if l.is_empty() { "" } else { "?" }, l.join("&"))
}
enum End {
    SignedOut,
    Dropped,
}

pub fn run(a: &Rc<App>) {
    let (api, store) = (a.api.clone(), a.store.clone());
    a.rt.spawn(async move {
        loop {
            sleep(EVERY).await;
            then(|a| a.refresh_later())
        }
    });
    a.rt.spawn(async move {
        let mut waiting = 2;
        loop {
            let listen = async {
                let c = store.load();
                if store.sign_in().is_none() {
                    return End::SignedOut;
                }
                let route = address(c.latest, c.calendar_notices);
                let r = match api.open("GET", &route, Body::Nothing, 7 * 86400).await {
                    Ok(r) => r,
                    Err(Error::GoneOut) => return End::SignedOut,
                    Err(_) => return End::Dropped,
                };
                let (mut flow, mut remainder) = (r.bytes_stream(), vec![]);
                while let Ok(Some(Ok(p))) = timeout(SILENCE, flow.next()).await {
                    for (label, caption) in events(&mut remainder, &p) {
                        waiting = 2;
                        if label == "pronto"
                            && store.load().latest == 0
                            && let Ok(n) = caption.parse()
                        {
                            store.change(|c| c.latest = n)
                        }
                        if label != "avviso" {
                            continue;
                        }
                        let Ok(v) = serde_json::from_str::<serde_json::Value>(&caption) else { continue };
                        // Written down before showing it: better to lose one in a crash than to repeat it forever.
                        if let Some(n) = v["id"].as_i64() {
                            store.change(|c| c.latest = n)
                        }
                        let d = &v["data"];
                        if d["type"] == "clear" {
                            for t in d["tags"].as_array().into_iter().flatten().filter_map(|t| t.as_str()) {
                                popups::clear(t)
                            }
                        } else if {
                            let c = store.load();
                            if d["event"] == true { c.calendar_notices } else { c.notices }
                        } {
                            popups::arrive(d.clone())
                        }
                        then(|a| a.refresh_later());
                    }
                }
                End::Dropped
            };
            let end = tokio::select! { f = listen => f, _ = WAKE.notified() => { waiting = 2; continue } };
            let between = match end {
                End::SignedOut => 60,
                End::Dropped => {
                    waiting = (waiting * 2).min(120);
                    waiting
                }
            };
            tokio::select! { _ = sleep(Duration::from_secs(between)) => {}, _ = WAKE.notified() => {} }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_asked() {
        assert_eq!(
            (address(0, false), address(0, true), address(7, true)),
            (
                "api/notifications".into(),
                "api/notifications?appuntamenti=1".into(),
                "api/notifications?da=7&appuntamenti=1".into()
            )
        )
    }
    #[test]
    fn events_in_pieces() {
        let mut r = vec![];
        assert!(events(&mut r, b":\n\nevent: pron").is_empty());
        assert_eq!(events(&mut r, b"to\ndata: 5\n\nevent: avviso\ndata: {\"a\":\"\xc3").len(), 1);
        assert_eq!(events(&mut r, b"\xa8\"}\n\n"), [("avviso".to_string(), "{\"a\":\"è\"}".to_string())]);
        assert!(r.is_empty());
    }
}

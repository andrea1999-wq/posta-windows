//! The round that fills the copy, as web/src/offline/collect.ts: the lists of the last days, then the messages still missing.
use crate::{
    api::{Api, Error, Outcome, escape},
    app::{App, embed, then},
    conversations::MailRef,
    kept::{Kept, lost},
    pec, search,
    stash::right_now,
    state::{Page, SENT, asked_for},
};
use serde_json::Value;
use std::{
    cell::Cell,
    collections::HashSet,
    rc::Rc,
    time::{Duration, Instant},
};

thread_local!(static ROUND: Cell<(bool, Option<Instant>)> = const { Cell::new((false, None)) });
pub fn is_running() -> bool {
    ROUND.get().0
}
/// How often, in seconds.
const EVERY: u64 = 3600;
/// Every few seconds: when it's time. With the server away it's tried again a little sooner.
pub fn tick(a: &Rc<App>) {
    // An older server doesn't give the messages for the copy.
    let older = {
        let p = a.p.borrow();
        p.io["version"].as_str().is_some_and(|v| !crate::state::has(v, (1, 25), (0, 40)))
    };
    if older || a.store.sign_in().is_none() {
        return;
    }
    let every = Duration::from_secs(if a.kept.is_away() { 60 } else { EVERY });
    if ROUND.get().1.is_none_or(|t| t.elapsed() >= every) {
        collect_now(a)
    }
}
pub fn collect_now(a: &Rc<App>) {
    if is_running() {
        return;
    }
    ROUND.set((true, Some(Instant::now())));
    let (api, k) = (a.api.clone(), a.kept.clone());
    a.rt.spawn(async move {
        let r = round(&api, &k).await;
        k.save();
        then(move |a| {
            ROUND.set((false, ROUND.get().1));
            match r {
                Ok(()) => {
                    a.store.change(|i| i.offline_at = right_now() as i64);
                    if a.kept.is_away() {
                        a.kept.away(false);
                        a.refresh()
                    }
                }
                Err(e) => {
                    if lost(&e) {
                        a.kept.away(true)
                    }
                    eprintln!("copia: {}", e.explain())
                }
            }
            crate::offline::drawn(a);
        });
    });
}
async fn round(api: &Api, k: &Kept) -> Outcome<()> {
    let g = k.stash.round();
    let folders = api.load("api/folders").await?;
    for folder in ["INBOX", SENT] {
        pages(api, k, g, folder, &folders).await?
    }
    k.trim();
    // It can be read from now on, while the texts come.
    k.save();
    let mut missing: Vec<_> = k.rows().into_iter().filter(|m| !k.has(&m.mail_ref)).collect();
    missing.sort_by_key(|m| -m.arrived);
    let mut bad = 0;
    for (n, m) in missing.iter().enumerate() {
        check_same_session(k, g)?;
        // The newest first, until the room chosen is almost full.
        if n % 20 == 0 && k.stash.nearly_full() {
            break;
        }
        match fetch_message(api, &m.mail_ref).await {
            Ok(v) => {
                k.put(&m.mail_ref, &v, search::when(m), g);
                bad = 0
            }
            Err(Error::Server { expired: true, .. } | Error::Server { status: 404, .. }) => {
                k.drop(std::slice::from_ref(&m.mail_ref))
            }
            Err(e) if e.unreachable() || e == Error::GoneOut => return Err(e),
            Err(_) => {
                bad += 1;
                if bad > 5 {
                    break;
                }
            }
        }
        // Slowly: whoever is reading comes first.
        tokio::time::sleep(Duration::from_millis(120)).await;
    }
    Ok(())
}
/// Signed out meanwhile.
fn check_same_session(k: &Kept, g: u64) -> Outcome<()> {
    if k.stash.round() == g { Ok(()) } else { Err(Error::Slow) }
}
/// The server doesn't take it as opened.
async fn fetch_message(api: &Api, r: &MailRef) -> Outcome<Value> {
    let mut v = api.load(&format!("api/offline/message?{}", asked_for(r))).await?;
    embed(api, r, &mut v).await;
    pec::open(api, r, &mut v, false).await?;
    Ok(v)
}
/// All the pages, back to the day; what the server no longer has there goes from here too.
async fn pages(api: &Api, k: &Kept, g: u64, folder: &str, folders: &Value) -> Outcome<()> {
    let before: HashSet<MailRef> = k.rows().into_iter().map(|m| m.mail_ref).collect();
    let (mut seen, mut silent, mut cursor): (HashSet<MailRef>, HashSet<String>, Option<String>) = Default::default();
    loop {
        let mut route = "api/messages?limit=100".to_string();
        if folder != "INBOX" {
            route += &format!("&folder={}", escape(folder))
        }
        if let Some(c) = &cursor {
            route += &format!("&cursor={}", escape(c))
        }
        let p: Page = serde_json::from_value(api.load(&route).await?).map_err(|_| Error::Slow)?;
        check_same_session(k, g)?;
        if p.reset || p.stale {
            return Ok(());
        }
        k.remember(&p);
        silent.extend(
            p.errors.iter().filter_map(|e| e["accountId"].as_str().map(String::from)).chain(p.pending.iter().cloned()),
        );
        seen.extend(p.messages.iter().map(|m| m.mail_ref.clone()));
        let old = !p.messages.is_empty() && p.messages.iter().all(|m| search::when(m) < k.since());
        cursor = p.cursor.filter(|_| !old);
        if cursor.is_none() {
            break;
        }
    }
    k.gone(&before, &seen, &places(folder, folders, &silent));
    Ok(())
}
/// The folders this list is made of; those of a mailbox that didn't answer aren't looked at.
fn places(folder: &str, folders: &Value, silent: &HashSet<String>) -> HashSet<(String, String)> {
    folders
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| c["accountId"].as_str().filter(|id| !silent.contains(*id)).map(|id| (id, &c["folders"])))
        .flat_map(|(id, l)| {
            l.as_array()
                .into_iter()
                .flatten()
                .filter(|f| if folder == "INBOX" { f["path"] == "INBOX" } else { f["specialUse"] == "sent" })
                .filter_map(move |f| Some((id.to_string(), f["path"].as_str()?.to_string())))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn folders_of_a_list() {
        let f = json!([
            {
                "accountId": "a",
                "folders": [{"path": "INBOX", "specialUse": null}, {"path": "Inviata", "specialUse": "sent"}],
            },
            {"accountId": "b", "folders": [{"path": "INBOX", "specialUse": null}]},
        ]);
        assert_eq!(
            places("INBOX", &f, &HashSet::from(["b".to_string()])),
            HashSet::from([("a".to_string(), "INBOX".to_string())])
        );
        assert_eq!(places(SENT, &f, &HashSet::new()), HashSet::from([("a".to_string(), "Inviata".to_string())]));
    }
}

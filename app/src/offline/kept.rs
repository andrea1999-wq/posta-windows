//! The mail of the last days kept on this computer, to be read when the server can't be reached; encrypted as the rest of what stays
//! here (`stash.rs`). Always there: one only chooses its room. While the copy is shown one can read and search, not act.
use crate::{
    api::{Api, Error, Outcome},
    conversations::{MailRef, Message},
    search,
    stash::{DAY, Stash, right_now},
    state::{Mail, Page, Where, asked_for},
    store::Store,
};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, UNIX_EPOCH},
};

/// The cursor of a list made here: the server has never seen it.
pub const HERE: &str = "offline:";
const PAGE: usize = 100;
/// The heaviest attachment kept.
const HEAVIEST: usize = 40 << 20;
const LONG: u64 = 400 * DAY;
/// Older mail isn't kept.
const DAYS: u64 = 90;

pub struct Kept {
    pub stash: Stash,
    store: Arc<Store>,
    rows: Mutex<Option<HashMap<MailRef, Message>>>,
    away: AtomicBool,
}
fn body(r: &MailRef) -> String {
    format!("m {}", asked_for(r))
}
fn file(route: &str) -> String {
    format!("a {route}")
}

impl Kept {
    pub fn new(store: Arc<Store>) -> Self {
        Kept {
            stash: Stash::new(store.dir.join("copia"), store.stash_key()).large(HEAVIEST),
            store,
            rows: Mutex::default(),
            away: AtomicBool::new(false),
        }
    }
    /// The server didn't answer: what is shown is the copy.
    pub fn is_away(&self) -> bool {
        self.away.load(Relaxed)
    }
    pub fn away(&self, yes: bool) {
        self.away.store(yes, Relaxed)
    }
    /// How long the server has before the copy is shown in its place.
    pub fn wait(&self) -> Duration {
        Duration::from_secs(5)
    }
    /// Older than this isn't kept.
    pub fn since(&self) -> i64 {
        right_now() as i64 - (DAYS * DAY) as i64
    }
    fn with<R>(&self, f: impl FnOnce(&mut HashMap<MailRef, Message>) -> R) -> R {
        let mut l = self.rows.lock().unwrap();
        f(l.get_or_insert_with(|| {
            self.stash
                .load("righe", LONG)
                .and_then(|b| serde_json::from_slice::<Vec<Message>>(&b).ok())
                .unwrap_or_default()
                .into_iter()
                .map(|m| (m.mail_ref.clone(), m))
                .collect()
        }))
    }
    pub fn rows(&self) -> Vec<Message> {
        self.with(|l| l.values().cloned().collect())
    }
    pub fn save(&self) {
        let (g, l) = (self.stash.round(), self.rows());
        if let Ok(b) = serde_json::to_vec(&l) {
            self.stash.write_down("righe", &b, g)
        }
    }
    /// The rows of a list just arrived from the server.
    pub fn remember(&self, p: &Page) {
        if p.stale {
            return;
        }
        let day = self.since();
        self.with(|l| {
            for m in p.messages.iter().chain(&p.related).filter(|m| search::when(m) >= day) {
                l.insert(m.mail_ref.clone(), m.clone());
            }
        });
    }
    /// An action the server carried out.
    pub fn acted(&self, which: &[MailRef], action: &Value) {
        let yes = action["value"] == true;
        match action["type"].as_str() {
            Some(k @ ("seen" | "flagged")) => self.with(|l| {
                for r in which {
                    if let Some(m) = l.get_mut(r) {
                        if k == "seen" { m.seen = yes } else { m.flagged = yes }
                    }
                }
            }),
            _ => self.drop(which),
        }
    }
    pub fn drop(&self, which: &[MailRef]) {
        self.with(|l| {
            for r in which {
                l.remove(r);
            }
        });
        for r in which {
            self.stash.forget(&body(r))
        }
    }
    /// Those that have become too old go, with their text.
    pub fn trim(&self) {
        let day = self.since();
        let old: Vec<MailRef> =
            self.with(|l| l.values().filter(|m| search::when(m) < day).map(|m| m.mail_ref.clone()).collect());
        self.drop(&old);
        self.stash.room(u64::from(self.store.load().offline_room) << 20);
    }
    pub fn has(&self, r: &MailRef) -> bool {
        self.stash.has(&body(r))
    }
    pub fn put(&self, r: &MailRef, v: &Value, arrived: i64, round: u64) {
        if arrived < self.since() {
            return;
        }
        // Its age on disk is that of the message: when the room is over, the oldest mail goes first.
        self.stash.write_as_of(
            &body(r),
            v.to_string().as_bytes(),
            round,
            UNIX_EPOCH + Duration::from_millis(arrived.max(0) as u64),
        );
    }
    pub fn message(&self, r: &MailRef) -> Option<Value> {
        self.stash.load(&body(r), LONG).and_then(|b| serde_json::from_slice(&b).ok())
    }

    /// What the server would answer, from the copy. None: never collected yet, an empty list would look like an empty mailbox.
    pub fn list(&self, mail: &Mail, place: &Where, cursor: Option<&str>) -> Option<Page> {
        if self.store.load().offline_at == 0 {
            return None;
        }
        let (mut here, others) = search::pick(self.rows(), mail, place, |m| {
            self.message(&m.mail_ref).and_then(|v| v["text"].as_str().map(Into::into)).unwrap_or_default()
        });
        let from = cursor.and_then(|c| c.strip_prefix(HERE)).and_then(|n| n.parse().ok()).unwrap_or(0).min(here.len());
        let more = here.len() > from + PAGE;
        here.truncate(from + PAGE);
        Some(Page {
            messages: here.split_off(from),
            related: if from == 0 { others } else { vec![] },
            cursor: more.then(|| format!("{HERE}{}", from + PAGE)),
            ..Default::default()
        })
    }
    /// An attachment: from the server, and once opened from here too.
    pub async fn attachment(&self, api: &Api, route: &str) -> Outcome<Vec<u8>> {
        let g = self.stash.round();
        match api.bytes(&format!("api/attachment?{route}")).await {
            Ok(b) => {
                self.stash.write_down(&file(route), &b, g);
                Ok(b)
            }
            Err(e) => match self.stash.load(&file(route), LONG) {
                Some(b) if lost(&e) => Ok(b),
                _ => Err(e),
            },
        }
    }
    pub fn empty_out(&self) {
        self.rows.lock().unwrap().take();
        self.away(false);
        self.stash.empty_out();
        self.store.change(|i| i.offline_at = 0)
    }
    /// Those in these folders that the server no longer lists. Only among `before`: one arrived meanwhile isn't missing, it is new.
    pub fn gone(&self, before: &HashSet<MailRef>, seen: &HashSet<MailRef>, places: &HashSet<(String, String)>) {
        let l: Vec<MailRef> = before
            .iter()
            .filter(|r| !seen.contains(r) && places.contains(&(r.account_id.clone(), r.folder.clone())))
            .cloned()
            .collect();
        self.drop(&l);
    }
}
/// The server isn't there, or it is the mailbox's own service that doesn't answer.
pub fn lost(e: &Error) -> bool {
    e.unreachable() || matches!(e, Error::Server { status: 502 | 504, .. })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn m(uid: i64, days: i64) -> Message {
        Message {
            mail_ref: MailRef { account_id: "c".into(), folder: "INBOX".into(), uid, uid_validity: "1".into() },
            arrived: right_now() as i64 - days * DAY as i64,
            ..Default::default()
        }
    }
    #[test]
    fn a_copy() {
        let d = crate::store::test_folder("copia");
        let store = Arc::new(Store::open(d.clone()));
        let k = Kept::new(store.clone());
        let page =
            Page { messages: (0..130).map(|n| m(n + 1, n / 50)).chain([m(500, 200)]).collect(), ..Default::default() };
        k.remember(&page);
        assert_eq!(k.rows().len(), 130, "non le vecchie");
        assert!(k.list(&Mail::default(), &Where::default(), None).is_none(), "mai raccolta");
        store.change(|i| i.offline_at = 1);
        let first = k.list(&Mail::default(), &Where::default(), None).unwrap();
        assert_eq!((first.messages.len(), first.cursor.as_deref()), (100, Some("offline:100")));
        assert_eq!(
            k.list(&Mail::default(), &Where::default(), first.cursor.as_deref()).map(|p| (p.messages.len(), p.cursor)),
            Some((30, None))
        );
        // The text, an action, and another program reading the same copy.
        let r = m(1, 0).mail_ref;
        k.put(&r, &json!({"text": "ciao"}), right_now() as i64, k.stash.round());
        k.acted(std::slice::from_ref(&r), &json!({"type": "seen", "value": true}));
        k.save();
        let other = Kept::new(store.clone());
        assert_eq!((other.message(&r).unwrap()["text"].clone(), other.with(|l| l[&r].seen)), (json!("ciao"), true));
        k.acted(std::slice::from_ref(&r), &json!({"type": "archive"}));
        assert!(!k.has(&r) && k.rows().len() == 129);
        let (a, b) = (m(2, 0).mail_ref, m(3, 0).mail_ref);
        k.gone(
            &HashSet::from([a.clone(), b.clone()]),
            &HashSet::from([a.clone()]),
            &HashSet::from([("c".into(), "INBOX".into())]),
        );
        assert!(k.rows().iter().any(|m| m.mail_ref == a) && !k.rows().iter().any(|m| m.mail_ref == b));
        k.with(|l| l.insert(m(600, 91).mail_ref, m(600, 91)));
        k.trim();
        assert!(k.rows().len() == 128 && k.rows().iter().all(|m| m.mail_ref.uid != 600));
        k.empty_out();
        assert!(k.rows().is_empty());
        std::fs::remove_dir_all(d).unwrap();
    }
}

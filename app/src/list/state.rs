//! What is known of the mail, and the rules on it: which list is shown, how it is asked for, how actions show at once. No
//! network and no windows here, so all of it has tests.
use crate::{
    api::escape,
    conversations::{MailRef, Message, Row, group_up},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Folder {
    pub path: String,
    pub name: String,
    pub delimiter: String,
    pub parent_path: String,
    pub special_use: Option<String>,
    pub selectable: bool,
    pub unread: Option<i64>,
    pub total: Option<i64>,
}
impl Folder {
    pub fn usage(&self) -> &str {
        if self.path == "INBOX" { "inbox" } else { self.special_use.as_deref().unwrap_or("") }
    }
    pub fn label(&self) -> String {
        match self.usage() {
            "inbox" => tr!("Posta in arrivo"),
            "sent" => tr!("Inviati"),
            "drafts" => tr!("Bozze"),
            "trash" => tr!("Cestino"),
            "archive" => tr!("Archivio"),
            "junk" => tr!("Spam"),
            "snoozed" => tr!("Posticipati"),
            _ => self.name.clone(),
        }
    }
    pub fn inner(&self) -> usize {
        if self.parent_path.is_empty() || self.delimiter.is_empty() {
            0
        } else {
            1 + self.parent_path.matches(&self.delimiter).count()
        }
    }
    /// Numbers only where they say something.
    pub fn unread_count(&self) -> i64 {
        if matches!(self.usage(), "sent" | "drafts" | "trash" | "snoozed") { 0 } else { self.unread.unwrap_or(0) }
    }
}
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Mailbox {
    pub id: String,
    pub name: String,
    #[serde(rename = "displayName")]
    pub display_name: String,
    pub email: String,
    pub color: String,
    pub imap: Value,
    pub oauth: Option<String>,
    /** The picture of its service. */
    #[serde(skip)]
    pub logo: String,
    #[serde(skip)]
    pub folders: Vec<Folder>,
    #[serde(skip)]
    pub error: Option<String>,
}
impl Mailbox {
    pub fn view(&self) -> &str {
        if self.name.trim().is_empty() { &self.email } else { &self.name }
    }
    pub fn for_usage(&self, usage: &str) -> Option<&Folder> {
        self.folders.iter().find(|c| c.usage() == usage)
    }
    pub fn sorted(&self) -> Vec<&Folder> {
        let mut l: Vec<_> = self.folders.iter().filter(|c| c.selectable).collect();
        l.sort_by_key(|c| {
            ["inbox", "snoozed", "drafts", "sent", "archive", "junk", "trash"]
                .iter()
                .position(|u| *u == c.usage())
                .unwrap_or(99)
        });
        l
    }
}

pub const SENT: &str = "\\Sent";
pub const SPAM: &str = "\\Junk";
pub const TRASH: &str = "\\Trash";
pub const DRAFTS: &str = "\\Drafts";
pub const STARS: &str = "\\Flagged";
pub const TOPIC: &str = "\\Topic:";

/// Which list is shown; without a mailbox: the inbox of all of them, or one of the folders of all together.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Where {
    pub mailbox: Option<String>,
    pub mail_folder: String,
    pub search: String,
    pub unread_only: bool,
}
impl Default for Where {
    fn default() -> Self {
        Where { mailbox: None, mail_folder: "INBOX".into(), search: String::new(), unread_only: false }
    }
}
/// Whether the server has something that came with `first`, or with `before` while versions still began with 0: two servers, two ways of counting.
pub fn has(version: &str, first: (u32, u32), before: (u32, u32)) -> bool {
    let mut n = version.split('.').map(|x| x.parse().unwrap_or(0));
    let v = (n.next().unwrap_or(0), n.next().unwrap_or(0));
    v >= if v.0 > 0 { first } else { before }
}
impl Where {
    pub fn of(mailbox: Option<&str>, mail_folder: &str) -> Self {
        Where { mailbox: mailbox.map(Into::into), mail_folder: mail_folder.into(), ..Default::default() }
    }
    pub fn usage<'a>(&self, p: &'a Mail) -> &'a str {
        if let Some(c) = &self.mailbox {
            return p.usage(c, &self.mail_folder);
        }
        match self.mail_folder.as_str() {
            SENT => "sent",
            SPAM => "junk",
            TRASH => "trash",
            DRAFTS => "drafts",
            STARS => "flagged",
            c if c.starts_with(TOPIC) => "topic",
            _ => "inbox",
        }
    }
    /// Drafts and starred: each message has its own row.
    pub fn together(&self, p: &Mail) -> bool {
        !matches!(self.usage(p), "drafts" | "flagged")
    }
    /// `quick`: what the server already remembers. `all`: something is on screen already, better all the results together.
    pub fn asked(&self, cursor: Option<&str>, quick: bool, fresh: bool, all: bool) -> String {
        let mut p = vec![];
        if let Some(c) = &self.mailbox {
            p.push(format!("accountId={}", escape(c)))
        }
        if self.mailbox.is_some() || self.mail_folder != "INBOX" {
            p.push(format!("folder={}", escape(&self.mail_folder)))
        }
        if let Some(c) = cursor {
            p.push(format!("cursor={}", escape(c)))
        }
        if !self.search.is_empty() {
            p.push(format!("q={}", escape(&self.search)))
        }
        for (yes, k) in [
            (self.unread_only, "unread=1"),
            (quick, "quick=1"),
            (!self.search.is_empty() && !all, "fast=1"),
            (fresh, "fresh=1"),
        ] {
            if yes {
                p.push(k.into())
            }
        }
        format!("api/messages?{}", p.join("&"))
    }
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Page {
    pub messages: Vec<Message>,
    pub related: Vec<Message>,
    pub cursor: Option<String>,
    pub errors: Vec<Value>,
    pub reset: bool,
    pub stale: bool,
    pub pending: Vec<String>,
}

#[derive(Default)]
pub struct Mail {
    pub io: Value,
    pub mailboxes: Vec<Mailbox>,
    pub topics: Vec<Value>,
    pub outbox: Vec<Value>,
    /** Sent, and nobody has answered yet. */
    pub awaited: Vec<Value>,
    /** Somebody who writes gets the automatic answer today. */
    pub away: bool,
    pub stars: i64,
    pub lookups: Vec<String>,
    pub place: Where,
    pub mails: Vec<Message>,
    pub rest: Vec<Message>,
    pub cursor: Option<String>,
    /// At least one answer has arrived: only then one can say it's empty.
    pub arrival: bool,
    /// Read while looking at "unread only": they stay until the list changes.
    pub keep: HashSet<MailRef>,
    /// Grows at every action: a reading started before no longer counts.
    pub round: u64,
}
/// The messages touched by an action, to put them back if the server says no.
pub struct Before {
    place: Where,
    mails: Vec<Message>,
    spots: HashMap<MailRef, usize>,
}

impl Mail {
    pub fn usage<'a>(&'a self, mailbox: &str, mail_folder: &str) -> &'a str {
        self.mailboxes
            .iter()
            .find(|c| c.id == mailbox)
            .and_then(|c| c.folders.iter().find(|f| f.path == mail_folder))
            .map_or(if mail_folder == "INBOX" { "inbox" } else { "" }, |f| f.usage())
    }
    pub fn own(&self, addr: &str) -> bool {
        self.mailboxes.iter().any(|c| c.email.eq_ignore_ascii_case(addr))
    }
    pub fn preference(&self, k: &str) -> &Value {
        &self.io["preferences"][k]
    }
    pub fn unread_count(&self) -> i64 {
        self.mailboxes.iter().filter_map(|c| c.for_usage("inbox")).map(|f| f.unread_count()).sum()
    }
    pub fn rows(&self) -> Vec<Row> {
        group_up(self.mails.clone(), self.rest.clone(), self.place.together(self))
    }
    pub fn go(&mut self, d: Where) {
        self.place = d;
        self.mails.clear();
        self.rest.clear();
        self.cursor = None;
        self.arrival = false;
        self.keep.clear();
        self.round += 1
    }

    /// The inbox divided into groups, unless one is searching or wants only the unread ones.
    pub fn smart(&self) -> bool {
        self.preference("smartInbox") == true
            && self.place.mail_folder == "INBOX"
            && self.place.search.is_empty()
            && !self.place.unread_only
    }

    /// The first page. What was loaded further down stays, if it still follows on from the new one.
    pub fn first_page(&mut self, p: Page) {
        let old = std::mem::take(&mut self.mails);
        let new_all: HashSet<MailRef> = p.messages.iter().map(|m| m.mail_ref.clone()).collect();
        // A list of the copy can't go on with a page of the server.
        let follows = !self.cursor.as_ref().is_some_and(|c| c.starts_with(crate::kept::HERE))
            && !p.reset
            && !p.stale
            && p.cursor.is_some()
            && self.cursor.is_some()
            && old.len() > p.messages.len()
            && old.iter().any(|m| new_all.contains(&m.mail_ref));
        let latest = p.messages.last().map_or(i64::MIN, |m| m.arrived);
        self.mails = p.messages;
        self.rest = p.related;
        if follows {
            self.mails.extend(old.into_iter().filter(|m| m.arrived < latest && !new_all.contains(&m.mail_ref)))
        } else {
            // Read just now with "unread only": they don't vanish from under the eyes.
            if self.place.unread_only {
                let t = &self.keep;
                self.mails
                    .extend(old.into_iter().filter(|m| t.contains(&m.mail_ref) && !new_all.contains(&m.mail_ref)));
                self.mails.sort_by_key(|m| -m.arrived)
            }
            self.cursor = p.cursor;
        }
        self.arrival |= !p.stale || !self.mails.is_empty();
    }
    pub fn other_page(&mut self, p: Page) {
        let already: HashSet<MailRef> = self.mails.iter().map(|m| m.mail_ref.clone()).collect();
        self.mails.extend(p.messages.into_iter().filter(|m| !already.contains(&m.mail_ref)));
        // Slower mailboxes come with later pages: their messages go in their place.
        self.mails.sort_by_key(|m| -m.arrived);
        self.rest.extend(p.related);
        self.cursor = p.cursor;
    }

    /// Shows at once what an action will do.
    pub fn at_once(&mut self, mail_ref: &[MailRef], action: &Value) -> Before {
        let targets: HashSet<&MailRef> = mail_ref.iter().collect();
        let before = Before {
            place: self.place.clone(),
            mails: self.mails.iter().filter(|m| targets.contains(&m.mail_ref)).cloned().collect(),
            spots: self
                .mails
                .iter()
                .enumerate()
                .filter(|(_, m)| targets.contains(&m.mail_ref))
                .map(|(i, m)| (m.mail_ref.clone(), i))
                .collect(),
        };
        self.round += 1;
        let (variant, yes) = (action["type"].as_str().unwrap_or(""), action["value"] == true);
        if variant == "seen" {
            for r in mail_ref {
                if yes {
                    self.keep.insert(r.clone());
                } else {
                    self.keep.remove(r);
                }
            }
        }
        // The numbers in the menu follow too, without waiting for the server.
        for m in self.mails.iter().filter(|m| targets.contains(&m.mail_ref)) {
            let d = match variant {
                "seen" if m.seen != yes => {
                    if yes {
                        -1
                    } else {
                        1
                    }
                }
                "seen" | "flagged" => 0,
                _ if !m.seen => -1,
                _ => 0,
            };
            if d != 0 {
                if let Some(u) = self
                    .mailboxes
                    .iter_mut()
                    .find(|c| c.id == m.mail_ref.account_id)
                    .and_then(|c| c.folders.iter_mut().find(|f| f.path == m.mail_ref.folder))
                    .and_then(|f| f.unread.as_mut())
                {
                    *u = (*u + d).max(0)
                }
            }
        }
        for l in [&mut self.mails, &mut self.rest] {
            match variant {
                "seen" => l.iter_mut().filter(|m| targets.contains(&m.mail_ref)).for_each(|m| m.seen = yes),
                "flagged" => l.iter_mut().filter(|m| targets.contains(&m.mail_ref)).for_each(|m| m.flagged = yes),
                _ => l.retain(|m| !targets.contains(&m.mail_ref)),
            }
        }
        before
    }
    /// The server said no. Only the messages of that action come back: the list may have changed meanwhile.
    pub fn come_back(&mut self, p: Before) {
        if p.place != self.place {
            return;
        }
        self.mails.retain(|m| !p.spots.contains_key(&m.mail_ref));
        for m in p.mails {
            let i = p.spots[&m.mail_ref].min(self.mails.len());
            self.mails.insert(i, m)
        }
        self.round += 1;
    }
}
/// Marking unread concerns only the latest: the others of the conversation have been seen.
pub fn to_mark(l: &[Row], read: bool) -> Vec<MailRef> {
    l.iter()
        .flat_map(|r| {
            if read {
                r.members.iter().filter(|m| !m.seen).map(|m| m.mail_ref.clone()).collect::<Vec<_>>()
            } else {
                r.members.iter().max_by_key(|m| m.arrived).map(|m| m.mail_ref.clone()).into_iter().collect()
            }
        })
        .collect()
}
pub fn to_star(l: &[Row], yes: bool) -> Vec<MailRef> {
    l.iter()
        .flat_map(|r| {
            if yes {
                vec![r.lead.mail_ref.clone()]
            } else {
                r.members.iter().filter(|m| m.flagged).map(|m| m.mail_ref.clone()).collect()
            }
        })
        .collect()
}
pub fn all(l: &[Row]) -> Vec<MailRef> {
    l.iter().flat_map(|r| r.members.iter().map(|m| m.mail_ref.clone())).collect()
}
pub fn action_body(mail_ref: &[MailRef], action: &Value) -> Value {
    json!({"messages": mail_ref, "action": action})
}
/// How a message is asked for.
pub fn asked_for(r: &MailRef) -> String {
    format!(
        "accountId={}&folder={}&uid={}&uidValidity={}",
        escape(&r.account_id),
        escape(&r.folder),
        r.uid,
        escape(&r.uid_validity)
    )
}
/// Opened once it can come from the disk, unless it holds something that changes by itself.
pub fn keepable(m: &Message) -> bool {
    m.snoozed_until.is_none() && m.reads.is_none() && !m.draft && m.spam.as_ref().is_none_or(|s| s.is_empty())
}

/// Where a notification leads: the addresses are those of the site ("web/src/core/routing.ts").
#[derive(Debug, PartialEq, Default)]
pub struct Meta {
    pub settings: bool,
    /** A folder of one mailbox, not of all of them. */
    pub choice: bool,
    pub mail_folder: String,
    /** Mailbox, validity, number. */
    pub which: Option<(String, String, i64)>,
}
pub fn from_notification(u: &str) -> Option<Meta> {
    if !u.starts_with('/') || u.starts_with("//") {
        return None;
    }
    let u = reqwest::Url::parse(&format!("https://x{u}")).ok()?;
    let asked_for = |k: &str| u.query_pairs().find(|x| x.0 == k).map(|x| x.1.into_owned());
    if asked_for("settings").is_some() {
        return Some(Meta { settings: true, ..Default::default() });
    }
    let open = asked_for("open").unwrap_or_default();
    let mut o = open.split('.');
    let number = |s: &str| !s.is_empty() && s.len() <= 20 && s.bytes().all(|b| b.is_ascii_digit());
    let which = match (o.next(), o.next(), o.next(), o.next()) {
        (Some(c), Some(v), Some(n), None) if !c.is_empty() && number(v) && number(n) => {
            Some((c.to_string(), v.to_string(), n.parse().ok()?))
        }
        _ => None,
    };
    let pieces: Vec<String> = u.path_segments()?.map(from_percent).collect();
    if pieces.len() >= 3 && pieces[0] == "mail" {
        return Some(Meta { choice: true, mail_folder: pieces[2..].join("/"), which, ..Default::default() });
    }
    Some(Meta {
        choice: asked_for("in").is_some(),
        mail_folder: asked_for("in").unwrap_or("INBOX".into()),
        which,
        ..Default::default()
    })
}
fn from_percent(s: &str) -> String {
    let (b, mut o, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        if b[i] == b'%'
            && let Some(x) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            o.push(x);
            i += 3
        } else {
            o.push(b[i]);
            i += 1
        }
    }
    String::from_utf8_lossy(&o).into_owned()
}
/// A row from the open message, when the list doesn't have it (yet).
pub fn from_read(r: &MailRef, v: &Value) -> Message {
    let mut v = v.clone();
    if let Some(o) = v.as_object_mut() {
        for k in ["category", "spam", "attachments"] {
            if o.get(k).is_some_and(Value::is_null) {
                o.remove(k);
            }
        }
    }
    Message { mail_ref: r.clone(), ..serde_json::from_value(v).unwrap_or_default() }
}

/// As `ICONS` in webui/web/src/sorting/components/Topics.tsx.
pub fn topic_icon(id: &str) -> &'static str {
    match id {
        "work" => "i_work",
        "orders" => "i_parcel",
        "market" => "i_shop",
        "bank" => "i_bank",
        "bills" => "i_receipt",
        "payslip" => "i_euro",
        "security" => "i_shield",
        "social" => "i_people",
        "promo" => "i_megaphone",
        "travel" => "i_plane",
        "events" => "i_calendar_now",
        "paperwork" => "i_text",
        "tech" => "i_computer",
        "games" => "i_game",
        _ => "i_categories",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn m(uid: i64) -> Message {
        Message {
            mail_ref: MailRef { account_id: "c".into(), folder: "INBOX".into(), uid, uid_validity: "1".into() },
            arrived: uid,
            subject: format!("n{uid}"),
            message_id: format!("<{uid}>"),
            ..Default::default()
        }
    }
    fn p(l: &[i64], cursor: Option<&str>) -> Page {
        Page { messages: l.iter().map(|n| m(*n)).collect(), cursor: cursor.map(Into::into), ..Default::default() }
    }
    fn uid(x: &Mail) -> Vec<i64> {
        x.mails.iter().map(|m| m.mail_ref.uid).collect()
    }
    fn mail() -> Mail {
        let mut x = Mail {
            mailboxes: vec![Mailbox {
                id: "c".into(),
                email: "io@example.com".into(),
                folders: vec![Folder { path: "INBOX".into(), selectable: true, unread: Some(5), ..Default::default() }],
                ..Default::default()
            }],
            ..Default::default()
        };
        x.first_page(p(&[9, 8, 7], Some("a")));
        x
    }
    #[test]
    fn the_same_things_on_both_servers() {
        for v in ["0.40", "0.41.2", "1.26", "1.28.0", "2.0"] {
            assert!(has(v, (1, 26), (0, 40)), "{v}")
        }
        for v in ["0.39", "1.25", "1.0", "", "x"] {
            assert!(!has(v, (1, 26), (0, 40)), "{v}")
        }
    }
    #[test]
    fn how_it_asks() {
        assert_eq!(Where::default().asked(None, true, false, false), "api/messages?quick=1");
        let d = Where { search: "da:anna x".into(), ..Where::of(Some("c 1"), "INBOX") };
        assert_eq!(
            d.asked(Some("z="), false, false, false),
            "api/messages?accountId=c%201&folder=INBOX&cursor=z%3D&q=da%3Aanna%20x&fast=1"
        );
        assert_eq!(Where::of(None, STARS).asked(None, false, true, true), "api/messages?folder=%5CFlagged&fresh=1");
    }
    #[test]
    fn pages() {
        let mut x = mail();
        x.other_page(p(&[7, 5, 4], Some("b")));
        assert_eq!(uid(&x), [9, 8, 7, 5, 4]);
        // One arrived and one left; what was further down stays, with its cursor.
        x.first_page(p(&[10, 9, 7], Some("a")));
        assert_eq!((uid(&x), x.cursor.as_deref()), (vec![10, 9, 7, 5, 4], Some("b")));
        x.first_page(Page { reset: true, ..p(&[2, 1], None) });
        assert_eq!((uid(&x), x.cursor.as_deref()), (vec![2, 1], None));
    }
    #[test]
    fn now_and_back() {
        let mut x = mail();
        let route = x.at_once(&[m(8).mail_ref], &json!({"type": "archive"}));
        assert_eq!((uid(&x), x.unread_count()), (vec![9, 7], 4));
        x.come_back(route);
        assert_eq!(uid(&x), [9, 8, 7]);
        let route = x.at_once(&[m(8).mail_ref], &json!({"type": "delete"}));
        x.go(Where::of(Some("c"), "Altro"));
        x.come_back(route);
        assert!(x.mails.is_empty());
    }
    #[test]
    fn read_ones_stay_with_the_filter() {
        let mut x = mail();
        x.place.unread_only = true;
        x.at_once(&[m(8).mail_ref], &json!({"type": "seen", "value": true}));
        x.first_page(p(&[9, 7], None));
        assert_eq!(uid(&x), [9, 8, 7]);
        assert!(x.mails[1].seen);
    }
    #[test]
    fn what_is_touched() {
        let r = vec![Row {
            lead: m(3),
            thread: vec![],
            members: vec![m(3), Message { seen: true, flagged: true, ..m(2) }],
        }];
        let u = |l: Vec<MailRef>| l.iter().map(|r| r.uid).collect::<Vec<_>>();
        assert_eq!(
            (u(to_mark(&r, true)), u(to_mark(&r, false)), u(to_star(&r, true)), u(to_star(&r, false)), u(all(&r))),
            (vec![3], vec![3], vec![3], vec![2], vec![3, 2])
        );
    }
    #[test]
    fn from_the_notices() {
        let m = from_notification("/mail/abc/Lavoro%2FAltro?open=abc.12.7").unwrap();
        assert_eq!(
            (m.choice, m.mail_folder.as_str(), m.which),
            (true, "Lavoro/Altro", Some(("abc".into(), "12".into(), 7)))
        );
        let m = from_notification("/?open=abc.12.7").unwrap();
        assert_eq!((m.choice, m.mail_folder.as_str(), m.which.is_some()), (false, "INBOX", true));
        assert!(from_notification("/?settings=sicurezza").unwrap().settings);
        assert!(
            from_notification("https://altro.example/?open=a.1.1").is_none()
                && from_notification("//altro/?open=a.1.1").is_none()
        );
        assert!(from_notification("/?open=a.1.x").unwrap().which.is_none());
    }
    #[test]
    fn from_open_one() {
        let r = MailRef { account_id: "a".into(), folder: "INBOX".into(), uid: 3, uid_validity: "1".into() };
        let m = from_read(
            &r,
            &json!({
                "accountId": "x",
                "folder": "y",
                "uid": 9,
                "uidValidity": "2",
                "subject": "Ciao",
                "from": [{"name": "Ida", "address": "ida@example.com"}],
                "to": [],
                "date": "2026-01-01T00:00:00Z",
                "messageId": null,
                "inReplyTo": null,
                "references": [],
                "seen": true,
                "category": null,
            }),
        );
        assert_eq!((m.mail_ref, m.subject.as_str(), m.from[0].view(), m.seen), (r, "Ciao", "Ida", true));
    }
}

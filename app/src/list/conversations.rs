//! Messages and conversations: as webui/shared/threads.ts, one row for all the messages that belong together.
use regex::Regex;
use serde::{Deserialize, Deserializer, Serialize};
use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};

/// `null` like a missing one.
fn or_default<'de, D: Deserializer<'de>, T: Default + Deserialize<'de>>(d: D) -> Result<T, D::Error> {
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Person {
    pub name: String,
    pub address: String,
    /** Version of the picture; empty: there is none; None: the server doesn't say. */
    pub photo: Option<String>,
}
impl Person {
    pub fn view(&self) -> &str {
        if self.name.trim().is_empty() { &self.address } else { &self.name }
    }
}

/// Where a message is on the server.
#[derive(Clone, Default, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MailRef {
    pub account_id: String,
    pub folder: String,
    pub uid: i64,
    pub uid_validity: String,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Message {
    #[serde(flatten)]
    pub mail_ref: MailRef,
    #[serde(deserialize_with = "or_default")]
    pub message_id: String,
    #[serde(deserialize_with = "or_default")]
    pub in_reply_to: String,
    #[serde(deserialize_with = "or_default")]
    pub references: Vec<String>,
    #[serde(deserialize_with = "or_default")]
    pub subject: String,
    pub from: Vec<Person>,
    pub to: Vec<Person>,
    pub date: String,
    pub snippet: String,
    pub seen: bool,
    pub flagged: bool,
    pub answered: bool,
    pub draft: bool,
    pub has_attachments: bool,
    pub size: i64,
    pub arrived: i64,
    pub category: String,
    pub topic: Option<String>,
    pub spam: Option<Vec<String>>,
    pub snoozed_until: Option<String>,
    /// How many times it was opened and when, if it left with the reading pixel.
    pub reads: Option<serde_json::Value>,
}
/// The newest listed message of a conversation, standing for all of it.
#[derive(Clone, Default, Debug)]
pub struct Row {
    pub lead: Message,
    /// Everything known, oldest first.
    pub thread: Vec<Message>,
    /// Those in the listed folder: actions apply to them, not to your replies in Sent.
    pub members: Vec<Message>,
}
impl Row {
    pub fn alone(m: Message) -> Self {
        Row { thread: vec![m.clone()], members: vec![m.clone()], lead: m }
    }
    pub fn is_read(&self) -> bool {
        self.members.iter().all(|m| m.seen)
    }
    pub fn star(&self) -> bool {
        self.members.iter().any(|m| m.flagged)
    }
    pub fn answer(&self) -> bool {
        self.members.iter().any(|m| m.answered)
    }
    pub fn attachments(&self) -> bool {
        self.thread.iter().any(|m| m.has_attachments)
    }
    pub fn has(&self, r: &MailRef) -> bool {
        self.thread.iter().any(|m| m.mail_ref == *r)
    }
}

static PREFIX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\s*(?:(?:re|aw|sv|antw|vs|fwd?|wg|tr|rif|ref)(?:\[\d+\])?\s*:|\[[^\]]{1,40}\])\s*")
        .expect("prefisso")
});
/// Without "Re:", "Fwd:" and mailing-list tags.
pub fn bare_subject(s: &str) -> String {
    let mut s = s;
    while let Some(m) = PREFIX.find(s) {
        s = &s[m.end()..]
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}
fn root_of(p: &mut [usize], mut i: usize) -> usize {
    while p[i] != i {
        p[i] = p[p[i]];
        i = p[i]
    }
    i
}
fn moment(m: &Message) -> i64 {
    crate::dates::instant(&m.date).unwrap_or(0)
}

pub fn group_up(mail_list: Vec<Message>, rest: Vec<Message>, together: bool) -> Vec<Row> {
    let mut known = HashSet::new();
    let mut all: Vec<Message> = mail_list.into_iter().filter(|m| known.insert(m.mail_ref.clone())).collect();
    if !together {
        return all.into_iter().map(Row::alone).collect();
    }
    let listed = all.len();
    all.extend(rest.into_iter().filter(|m| known.insert(m.mail_ref.clone())));
    let mut parent_of: Vec<usize> = (0..all.len()).collect();
    let mut for_id: HashMap<(&str, String, &str), usize> = HashMap::new();
    for (i, m) in all.iter().enumerate() {
        let o = bare_subject(&m.subject);
        for id in [&m.message_id, &m.in_reply_to].into_iter().chain(&m.references).filter(|x| !x.is_empty()) {
            match for_id.get(&(m.mail_ref.account_id.as_str(), o.clone(), id.as_str())) {
                Some(&j) => {
                    let (a, b) = (root_of(&mut parent_of, i), root_of(&mut parent_of, j));
                    parent_of[a] = b
                }
                None => {
                    for_id.insert((&m.mail_ref.account_id, o.clone(), id), i);
                }
            }
        }
    }
    let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
    for i in 0..all.len() {
        let r = root_of(&mut parent_of, i);
        groups.entry(r).or_default().push(i)
    }
    let mut rows = vec![];
    for i in 0..listed {
        // The first listed message of a group is its newest.
        let r = root_of(&mut parent_of, i);
        let Some(g) = groups.remove(&r) else { continue };
        let lead = all[i].clone();
        let (members, outside): (Vec<_>, Vec<_>) =
            g.into_iter().map(|j| all[j].clone()).partition(|m| m.mail_ref.folder == lead.mail_ref.folder);
        // Mail to oneself is in two folders: shown once.
        let mut id = HashSet::new();
        let mut thread: Vec<Message> = members
            .iter()
            .chain(&outside)
            .filter(|m| m.message_id.is_empty() || id.insert(m.message_id.clone()))
            .cloned()
            .collect();
        thread.sort_by_key(|m| (moment(m), m.mail_ref.uid));
        rows.push(Row { lead, thread, members });
    }
    rows
}

fn label(p: &Person) -> String {
    match p.name.split_whitespace().next() {
        Some(n) => n.trim_end_matches(',').into(),
        None => p.address.split('@').next().unwrap_or("").into(),
    }
}
/// Who took part: the full name if it's one, first names if they are several.
pub fn attendees(thread: &[Message], own: impl Fn(&str) -> bool) -> String {
    let mut known = HashSet::new();
    let l: Vec<(&Person, bool)> = thread
        .iter()
        .filter_map(|m| m.from.first())
        .map(|p| (p, own(&p.address)))
        .filter(|(p, io)| known.insert(if *io { String::new() } else { p.address.to_lowercase() }))
        .collect();
    let io = || tr!("io");
    match l.as_slice() {
        [] => String::new(),
        [(p, me)] => {
            if *me {
                io()
            } else {
                p.view().into()
            }
        }
        _ => {
            let n: Vec<String> = l.iter().map(|(p, me)| if *me { io() } else { label(p) }).collect();
            if n.len() > 3 { format!("{} … {}", n[..2].join(", "), n[n.len() - 1]) } else { n.join(", ") }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn m(uid: i64, mail_folder: &str, id: &str, a: &str, subject_line: &str) -> Message {
        serde_json::from_value(serde_json::json!({
            "accountId": "c",
            "folder": mail_folder,
            "uid": uid,
            "uidValidity": "1",
            "messageId": id,
            "inReplyTo": if a.is_empty() { None } else { Some(a) },
            "references": [],
            "subject": subject_line,
            "from": [{"name": format!("Nome{uid} Cognome"), "address": format!("p{uid}@example.com")}],
            "date": format!("2026-01-{:02}T10:00:00Z", uid),
            "seen": uid != 2,
            "altro": 1,
        }))
        .unwrap()
    }
    #[test]
    fn together_who_replies() {
        let r = group_up(
            vec![
                m(3, "INBOX", "<c>", "<b>", "Re: Ciao"),
                m(2, "INBOX", "<z>", "", "Altro"),
                m(1, "INBOX", "<a>", "", "ciao"),
            ],
            vec![
                m(2, "Sent", "<b>", "<a>", "RE: [lista] Ciao"),
                m(3, "Sent", "<c>", "<b>", "Re: Ciao"),
                m(9, "Sent", "<solo>", "", "x"),
            ],
            true,
        );
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].thread.iter().map(|m| m.message_id.as_str()).collect::<Vec<_>>(), ["<a>", "<b>", "<c>"]);
        assert_eq!((r[0].members.len(), r[0].is_read(), r[1].is_read()), (2, true, false));
    }
    #[test]
    fn separated() {
        // Same reference but another subject, and drafts one by one.
        assert_eq!(
            group_up(vec![m(2, "I", "<b>", "<a>", "Nuovo"), m(1, "I", "<a>", "", "Ciao")], vec![], true).len(),
            2
        );
        assert_eq!(
            group_up(
                vec![m(2, "I", "<b>", "<a>", "Re: Ciao"), m(1, "I", "<a>", "", "Ciao"), m(1, "I", "<a>", "", "Ciao")],
                vec![],
                false
            )
            .len(),
            2
        );
    }
    #[test]
    fn who_writes() {
        let f: Vec<_> = (1..=4).map(|n| m(n, "I", "", "", "")).collect();
        assert_eq!(attendees(&f[..1], |_| false), "Nome1 Cognome");
        assert_eq!(attendees(&f[..3], |_| false), "Nome1, Nome2, Nome3");
        assert_eq!(attendees(&f, |_| false), "Nome1, Nome2 … Nome4");
    }
}

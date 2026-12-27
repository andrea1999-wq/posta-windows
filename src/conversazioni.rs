//! Messages and conversations: as webui/shared/threads.ts, one row for all the messages that belong together.
use regex::Regex;
use serde::{Deserialize, Deserializer, Serialize};
use std::{collections::{HashMap, HashSet}, sync::LazyLock};

/// `null` like a missing one.
fn vuoto<'de, D: Deserializer<'de>, T: Default + Deserialize<'de>>(d: D) -> Result<T, D::Error> { Ok(Option::<T>::deserialize(d)?.unwrap_or_default()) }

#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Persona { pub name: String, pub address: String, /** Version of the picture; empty: there is none; None: the server doesn't say. */ pub photo: Option<String> }
impl Persona { pub fn vista(&self) -> &str { if self.name.trim().is_empty() { &self.address } else { &self.name } } }

/// Where a message is on the server.
#[derive(Clone, Default, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Rif { pub account_id: String, pub folder: String, pub uid: i64, pub uid_validity: String }

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Messaggio {
    #[serde(flatten)] pub rif: Rif,
    #[serde(deserialize_with = "vuoto")] pub message_id: String,
    #[serde(deserialize_with = "vuoto")] pub in_reply_to: String,
    #[serde(deserialize_with = "vuoto")] pub references: Vec<String>,
    #[serde(deserialize_with = "vuoto")] pub subject: String,
    pub from: Vec<Persona>, pub to: Vec<Persona>,
    pub date: String, pub snippet: String,
    pub seen: bool, pub flagged: bool, pub answered: bool, pub draft: bool, pub has_attachments: bool,
    pub size: i64, pub arrived: i64, pub category: String,
    pub topic: Option<String>, pub spam: Option<Vec<String>>, pub snoozed_until: Option<String>,
}
/// The newest listed message of a conversation, standing for all of it.
#[derive(Clone, Default, Debug)]
pub struct Riga {
    pub capo: Messaggio,
    /// Everything known, oldest first.
    pub filo: Vec<Messaggio>,
    /// Those in the listed folder: actions apply to them, not to your replies in Sent.
    pub membri: Vec<Messaggio>,
}
impl Riga {
    pub fn sola(m: Messaggio) -> Self { Riga { filo: vec![m.clone()], membri: vec![m.clone()], capo: m } }
    pub fn letta(&self) -> bool { self.membri.iter().all(|m| m.seen) }
    pub fn stella(&self) -> bool { self.membri.iter().any(|m| m.flagged) }
    pub fn risposta(&self) -> bool { self.membri.iter().any(|m| m.answered) }
    pub fn allegati(&self) -> bool { self.filo.iter().any(|m| m.has_attachments) }
    pub fn ha(&self, r: &Rif) -> bool { self.filo.iter().any(|m| m.rif == *r) }
}

static PREFISSO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*(?:(?:re|aw|sv|antw|vs|fwd?|wg|tr|rif|ref)(?:\[\d+\])?\s*:|\[[^\]]{1,40}\])\s*").expect("prefisso"));
/// Without "Re:", "Fwd:" and mailing-list tags.
pub fn oggetto_nudo(s: &str) -> String {
    let mut s = s;
    while let Some(m) = PREFISSO.find(s) { s = &s[m.end()..] }
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}
fn radice(p: &mut [usize], mut i: usize) -> usize { while p[i] != i { p[i] = p[p[i]]; i = p[i] } i }
fn quando(m: &Messaggio) -> i64 { crate::tempo::istante(&m.date).unwrap_or(0) }

pub fn raggruppa(elenco: Vec<Messaggio>, altri: Vec<Messaggio>, insieme: bool) -> Vec<Riga> {
    let mut visti = HashSet::new();
    let mut tutti: Vec<Messaggio> = elenco.into_iter().filter(|m| visti.insert(m.rif.clone())).collect();
    if !insieme { return tutti.into_iter().map(Riga::sola).collect() }
    let elencati = tutti.len();
    tutti.extend(altri.into_iter().filter(|m| visti.insert(m.rif.clone())));
    let mut padre: Vec<usize> = (0..tutti.len()).collect();
    let mut per_id: HashMap<(&str, String, &str), usize> = HashMap::new();
    for (i, m) in tutti.iter().enumerate() {
        let o = oggetto_nudo(&m.subject);
        for id in [&m.message_id, &m.in_reply_to].into_iter().chain(&m.references).filter(|x| !x.is_empty()) {
            match per_id.get(&(m.rif.account_id.as_str(), o.clone(), id.as_str())) {
                Some(&j) => { let (a, b) = (radice(&mut padre, i), radice(&mut padre, j)); padre[a] = b }
                None => { per_id.insert((&m.rif.account_id, o.clone(), id), i); }
            }
        }
    }
    let mut gruppi: HashMap<usize, Vec<usize>> = HashMap::new();
    for i in 0..tutti.len() { let r = radice(&mut padre, i); gruppi.entry(r).or_default().push(i) }
    let mut righe = vec![];
    for i in 0..elencati {
        // The first listed message of a group is its newest.
        let r = radice(&mut padre, i);
        let Some(g) = gruppi.remove(&r) else { continue };
        let capo = tutti[i].clone();
        let (membri, fuori): (Vec<_>, Vec<_>) = g.into_iter().map(|j| tutti[j].clone()).partition(|m| m.rif.folder == capo.rif.folder);
        // Mail to oneself is in two folders: shown once.
        let mut id = HashSet::new();
        let mut filo: Vec<Messaggio> = membri.iter().chain(&fuori).filter(|m| m.message_id.is_empty() || id.insert(m.message_id.clone())).cloned().collect();
        filo.sort_by_key(|m| (quando(m), m.rif.uid));
        righe.push(Riga { capo, filo, membri });
    }
    righe
}

fn nome(p: &Persona) -> String { match p.name.split_whitespace().next() { Some(n) => n.trim_end_matches(',').into(), None => p.address.split('@').next().unwrap_or("").into() } }
/// Who took part: the full name if it's one, first names if they are several.
pub fn partecipanti(filo: &[Messaggio], mio: impl Fn(&str) -> bool) -> String {
    let mut visti = HashSet::new();
    let l: Vec<(&Persona, bool)> = filo.iter().filter_map(|m| m.from.first()).map(|p| (p, mio(&p.address))).filter(|(p, io)| visti.insert(if *io { String::new() } else { p.address.to_lowercase() })).collect();
    let io = || tr!("io");
    match l.as_slice() {
        [] => String::new(),
        [(p, me)] => if *me { io() } else { p.vista().into() },
        _ => {
            let n: Vec<String> = l.iter().map(|(p, me)| if *me { io() } else { nome(p) }).collect();
            if n.len() > 3 { format!("{} … {}", n[..2].join(", "), n[n.len() - 1]) } else { n.join(", ") }
        }
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    fn m(uid: i64, cartella: &str, id: &str, a: &str, oggetto: &str) -> Messaggio {
        serde_json::from_value(serde_json::json!({"accountId": "c", "folder": cartella, "uid": uid, "uidValidity": "1", "messageId": id, "inReplyTo": if a.is_empty() { None } else { Some(a) }, "references": [], "subject": oggetto, "from": [{"name": format!("Nome{uid} Cognome"), "address": format!("p{uid}@example.com")}], "date": format!("2026-01-{:02}T10:00:00Z", uid), "seen": uid != 2, "altro": 1})).unwrap()
    }
    #[test]
    fn insieme_chi_si_risponde() {
        let r = raggruppa(vec![m(3, "INBOX", "<c>", "<b>", "Re: Ciao"), m(2, "INBOX", "<z>", "", "Altro"), m(1, "INBOX", "<a>", "", "ciao")], vec![m(2, "Sent", "<b>", "<a>", "RE: [lista] Ciao"), m(3, "Sent", "<c>", "<b>", "Re: Ciao"), m(9, "Sent", "<solo>", "", "x")], true);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].filo.iter().map(|m| m.message_id.as_str()).collect::<Vec<_>>(), ["<a>", "<b>", "<c>"]);
        assert_eq!((r[0].membri.len(), r[0].letta(), r[1].letta()), (2, true, false));
    }
    #[test]
    fn separati() {
        // Same reference but another subject, and drafts one by one.
        assert_eq!(raggruppa(vec![m(2, "I", "<b>", "<a>", "Nuovo"), m(1, "I", "<a>", "", "Ciao")], vec![], true).len(), 2);
        assert_eq!(raggruppa(vec![m(2, "I", "<b>", "<a>", "Re: Ciao"), m(1, "I", "<a>", "", "Ciao"), m(1, "I", "<a>", "", "Ciao")], vec![], false).len(), 2);
    }
    #[test]
    fn chi_scrive() {
        let f: Vec<_> = (1..=4).map(|n| m(n, "I", "", "", "")).collect();
        assert_eq!(partecipanti(&f[..1], |_| false), "Nome1 Cognome");
        assert_eq!(partecipanti(&f[..3], |_| false), "Nome1, Nome2, Nome3");
        assert_eq!(partecipanti(&f, |_| false), "Nome1, Nome2 … Nome4");
    }
}

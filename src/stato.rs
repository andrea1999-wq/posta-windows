//! What is known of the mail, and the rules on it: which list is shown, how it is asked for, how actions show at once. No
//! network and no windows here, so all of it has tests.
use crate::{api::q, conversazioni::{Messaggio, Riga, Rif, raggruppa}};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Cartella { pub path: String, pub name: String, pub delimiter: String, pub parent_path: String, pub special_use: Option<String>, pub selectable: bool, pub unread: Option<i64>, pub total: Option<i64> }
impl Cartella {
    pub fn uso(&self) -> &str { if self.path == "INBOX" { "inbox" } else { self.special_use.as_deref().unwrap_or("") } }
    pub fn nome(&self) -> String {
        match self.uso() { "inbox" => tr!("Posta in arrivo"), "sent" => tr!("Inviati"), "drafts" => tr!("Bozze"), "trash" => tr!("Cestino"), "archive" => tr!("Archivio"), "junk" => tr!("Spam"), "snoozed" => tr!("Posticipati"), _ => self.name.clone() }
    }
    pub fn dentro(&self) -> usize { if self.parent_path.is_empty() || self.delimiter.is_empty() { 0 } else { 1 + self.parent_path.matches(&self.delimiter).count() } }
    /// Numbers only where they say something.
    pub fn da_leggere(&self) -> i64 { if matches!(self.uso(), "sent" | "drafts" | "trash" | "snoozed") { 0 } else { self.unread.unwrap_or(0) } }
}
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Casella { pub id: String, pub name: String, #[serde(rename = "displayName")] pub display_name: String, pub email: String, pub color: String, #[serde(skip)] pub cartelle: Vec<Cartella>, #[serde(skip)] pub errore: Option<String> }
impl Casella {
    pub fn vista(&self) -> &str { if self.name.trim().is_empty() { &self.email } else { &self.name } }
    pub fn per_uso(&self, uso: &str) -> Option<&Cartella> { self.cartelle.iter().find(|c| c.uso() == uso) }
    pub fn ordinate(&self) -> Vec<&Cartella> {
        let mut l: Vec<_> = self.cartelle.iter().filter(|c| c.selectable).collect();
        l.sort_by_key(|c| ["inbox", "snoozed", "drafts", "sent", "archive", "junk", "trash"].iter().position(|u| *u == c.uso()).unwrap_or(99));
        l
    }
}

pub const INVIATI: &str = "\\Sent";
pub const SPAM: &str = "\\Junk";
pub const CESTINO: &str = "\\Trash";
pub const BOZZE: &str = "\\Drafts";
pub const STELLE: &str = "\\Flagged";
pub const ARGOMENTO: &str = "\\Topic:";

/// Which list is shown; without a mailbox: the inbox of all of them, or one of the folders of all together.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Dove { pub casella: Option<String>, pub cartella: String, pub cerca: String, pub non_letti: bool }
impl Default for Dove { fn default() -> Self { Dove { casella: None, cartella: "INBOX".into(), cerca: String::new(), non_letti: false } } }
impl Dove {
    pub fn di(casella: Option<&str>, cartella: &str) -> Self { Dove { casella: casella.map(Into::into), cartella: cartella.into(), ..Default::default() } }
    pub fn uso<'a>(&self, p: &'a Posta) -> &'a str {
        if let Some(c) = &self.casella { return p.uso(c, &self.cartella) }
        match self.cartella.as_str() { INVIATI => "sent", SPAM => "junk", CESTINO => "trash", BOZZE => "drafts", STELLE => "flagged", c if c.starts_with(ARGOMENTO) => "topic", _ => "inbox" }
    }
    /// Drafts and starred: each message has its own row.
    pub fn insieme(&self, p: &Posta) -> bool { !matches!(self.uso(p), "drafts" | "flagged") }
    /// `svelta`: what the server already remembers. `tutti`: something is on screen already, better all the results together.
    pub fn chiesta(&self, cursore: Option<&str>, svelta: bool, fresco: bool, tutti: bool) -> String {
        let mut p = vec![];
        if let Some(c) = &self.casella { p.push(format!("accountId={}", q(c))) }
        if self.casella.is_some() || self.cartella != "INBOX" { p.push(format!("folder={}", q(&self.cartella))) }
        if let Some(c) = cursore { p.push(format!("cursor={}", q(c))) }
        if !self.cerca.is_empty() { p.push(format!("q={}", q(&self.cerca))) }
        for (si, k) in [(self.non_letti, "unread=1"), (svelta, "quick=1"), (!self.cerca.is_empty() && !tutti, "fast=1"), (fresco, "fresh=1")] { if si { p.push(k.into()) } }
        format!("api/messages?{}", p.join("&"))
    }
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Pagina { pub messages: Vec<Messaggio>, pub related: Vec<Messaggio>, pub cursor: Option<String>, pub errors: Vec<Value>, pub reset: bool, pub stale: bool, pub pending: Vec<String> }

#[derive(Default)]
pub struct Posta {
    pub io: Value,
    pub caselle: Vec<Casella>,
    pub argomenti: Vec<Value>,
    pub uscita: Vec<Value>,
    pub stelle: i64,
    pub ricerche: Vec<String>,
    pub dove: Dove,
    pub messaggi: Vec<Messaggio>, pub altri: Vec<Messaggio>, pub cursore: Option<String>,
    /// At least one answer has arrived: only then one can say it's empty.
    pub arrivata: bool,
    /// Read while looking at "unread only": they stay until the list changes.
    pub tieni: HashSet<Rif>,
    /// Grows at every action: a reading started before no longer counts.
    pub giro: u64,
}
/// The messages touched by an action, to put them back if the server says no.
pub struct Prima { dove: Dove, messaggi: Vec<Messaggio>, posti: HashMap<Rif, usize> }

impl Posta {
    pub fn uso<'a>(&'a self, casella: &str, cartella: &str) -> &'a str { self.caselle.iter().find(|c| c.id == casella).and_then(|c| c.cartelle.iter().find(|f| f.path == cartella)).map_or(if cartella == "INBOX" { "inbox" } else { "" }, |f| f.uso()) }
    pub fn mio(&self, indirizzo: &str) -> bool { self.caselle.iter().any(|c| c.email.eq_ignore_ascii_case(indirizzo)) }
    pub fn preferenza(&self, k: &str) -> &Value { &self.io["preferences"][k] }
    pub fn da_leggere(&self) -> i64 { self.caselle.iter().filter_map(|c| c.per_uso("inbox")).map(|f| f.da_leggere()).sum() }
    pub fn righe(&self) -> Vec<Riga> { raggruppa(self.messaggi.clone(), self.altri.clone(), self.dove.insieme(self)) }
    pub fn vai(&mut self, d: Dove) { self.dove = d; self.messaggi.clear(); self.altri.clear(); self.cursore = None; self.arrivata = false; self.tieni.clear(); self.giro += 1 }

    /// The first page. What was loaded further down stays, if it still follows on from the new one.
    pub fn prima_pagina(&mut self, p: Pagina) {
        let vecchi = std::mem::take(&mut self.messaggi);
        let nuovi: HashSet<Rif> = p.messages.iter().map(|m| m.rif.clone()).collect();
        let segue = !p.reset && !p.stale && p.cursor.is_some() && self.cursore.is_some() && vecchi.len() > p.messages.len() && vecchi.iter().any(|m| nuovi.contains(&m.rif));
        let ultimo = p.messages.last().map_or(i64::MIN, |m| m.arrived);
        self.messaggi = p.messages;
        self.altri = p.related;
        if segue { self.messaggi.extend(vecchi.into_iter().filter(|m| m.arrived < ultimo && !nuovi.contains(&m.rif))) } else {
            // Read just now with "unread only": they don't vanish from under the eyes.
            if self.dove.non_letti { let t = &self.tieni; self.messaggi.extend(vecchi.into_iter().filter(|m| t.contains(&m.rif) && !nuovi.contains(&m.rif))); self.messaggi.sort_by_key(|m| -m.arrived) }
            self.cursore = p.cursor;
        }
        self.arrivata |= !p.stale || !self.messaggi.is_empty();
    }
    pub fn altra_pagina(&mut self, p: Pagina) {
        let gia: HashSet<Rif> = self.messaggi.iter().map(|m| m.rif.clone()).collect();
        self.messaggi.extend(p.messages.into_iter().filter(|m| !gia.contains(&m.rif)));
        // Slower mailboxes come with later pages: their messages go in their place.
        self.messaggi.sort_by_key(|m| -m.arrived);
        self.altri.extend(p.related);
        self.cursore = p.cursor;
    }

    /// Shows at once what an action will do.
    pub fn subito(&mut self, rif: &[Rif], azione: &Value) -> Prima {
        let quali: HashSet<&Rif> = rif.iter().collect();
        let prima = Prima { dove: self.dove.clone(), messaggi: self.messaggi.iter().filter(|m| quali.contains(&m.rif)).cloned().collect(), posti: self.messaggi.iter().enumerate().filter(|(_, m)| quali.contains(&m.rif)).map(|(i, m)| (m.rif.clone(), i)).collect() };
        self.giro += 1;
        let (tipo, si) = (azione["type"].as_str().unwrap_or(""), azione["value"] == true);
        if tipo == "seen" { for r in rif { if si { self.tieni.insert(r.clone()); } else { self.tieni.remove(r); } } }
        // The numbers in the menu follow too, without waiting for the server.
        for m in self.messaggi.iter().filter(|m| quali.contains(&m.rif)) {
            let d = match tipo { "seen" if m.seen != si => if si { -1 } else { 1 }, "seen" | "flagged" => 0, _ if !m.seen => -1, _ => 0 };
            if d != 0 { if let Some(u) = self.caselle.iter_mut().find(|c| c.id == m.rif.account_id).and_then(|c| c.cartelle.iter_mut().find(|f| f.path == m.rif.folder)).and_then(|f| f.unread.as_mut()) { *u = (*u + d).max(0) } }
        }
        for l in [&mut self.messaggi, &mut self.altri] {
            match tipo {
                "seen" => l.iter_mut().filter(|m| quali.contains(&m.rif)).for_each(|m| m.seen = si),
                "flagged" => l.iter_mut().filter(|m| quali.contains(&m.rif)).for_each(|m| m.flagged = si),
                _ => l.retain(|m| !quali.contains(&m.rif)),
            }
        }
        prima
    }
    /// The server said no. Only the messages of that action come back: the list may have changed meanwhile.
    pub fn torna(&mut self, p: Prima) {
        if p.dove != self.dove { return }
        self.messaggi.retain(|m| !p.posti.contains_key(&m.rif));
        for m in p.messaggi { let i = p.posti[&m.rif].min(self.messaggi.len()); self.messaggi.insert(i, m) }
        self.giro += 1;
    }
}
/// Marking unread concerns only the latest: the others of the conversation have been seen.
pub fn da_segnare(l: &[Riga], letto: bool) -> Vec<Rif> {
    l.iter().flat_map(|r| if letto { r.membri.iter().filter(|m| !m.seen).map(|m| m.rif.clone()).collect::<Vec<_>>() } else { r.membri.iter().max_by_key(|m| m.arrived).map(|m| m.rif.clone()).into_iter().collect() }).collect()
}
pub fn da_stellare(l: &[Riga], si: bool) -> Vec<Rif> { l.iter().flat_map(|r| if si { vec![r.capo.rif.clone()] } else { r.membri.iter().filter(|m| m.flagged).map(|m| m.rif.clone()).collect() }).collect() }
pub fn tutti(l: &[Riga]) -> Vec<Rif> { l.iter().flat_map(|r| r.membri.iter().map(|m| m.rif.clone())).collect() }
pub fn corpo_azione(rif: &[Rif], azione: &Value) -> Value { json!({"messages": rif, "action": azione}) }
/// How a message is asked for.
pub fn chiesto(r: &Rif) -> String { format!("accountId={}&folder={}&uid={}&uidValidity={}", q(&r.account_id), q(&r.folder), r.uid, q(&r.uid_validity)) }
/// Opened once it can come from the disk, unless it holds something that changes by itself.
pub fn tenibile(m: &Messaggio) -> bool { m.snoozed_until.is_none() && !m.draft && m.spam.as_ref().is_none_or(|s| s.is_empty()) }

/// Where a notification leads: the addresses are those of the site ("web/src/routing.ts").
#[derive(Debug, PartialEq, Default)]
pub struct Meta { pub impostazioni: bool, /** A folder of one mailbox, not of all of them. */ pub una: bool, pub cartella: String, /** Mailbox, validity, number. */ pub quale: Option<(String, String, i64)> }
pub fn da_avviso(u: &str) -> Option<Meta> {
    if !u.starts_with('/') || u.starts_with("//") { return None }
    let u = reqwest::Url::parse(&format!("https://x{u}")).ok()?;
    let chiesto = |k: &str| u.query_pairs().find(|x| x.0 == k).map(|x| x.1.into_owned());
    if chiesto("settings").is_some() { return Some(Meta { impostazioni: true, ..Default::default() }) }
    let apri = chiesto("open").unwrap_or_default();
    let mut o = apri.split('.');
    let numero = |s: &str| !s.is_empty() && s.len() <= 20 && s.bytes().all(|b| b.is_ascii_digit());
    let quale = match (o.next(), o.next(), o.next(), o.next()) { (Some(c), Some(v), Some(n), None) if !c.is_empty() && numero(v) && numero(n) => Some((c.to_string(), v.to_string(), n.parse().ok()?)), _ => None };
    let pezzi: Vec<String> = u.path_segments()?.map(da_percento).collect();
    if pezzi.len() >= 3 && pezzi[0] == "mail" { return Some(Meta { una: true, cartella: pezzi[2..].join("/"), quale, ..Default::default() }) }
    Some(Meta { una: chiesto("in").is_some(), cartella: chiesto("in").unwrap_or("INBOX".into()), quale, ..Default::default() })
}
fn da_percento(s: &str) -> String {
    let (b, mut o, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() { if b[i] == b'%' && let Some(x) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) { o.push(x); i += 3 } else { o.push(b[i]); i += 1 } }
    String::from_utf8_lossy(&o).into_owned()
}
/// A row from the open message, when the list doesn't have it (yet).
pub fn da_letto(r: &Rif, v: &Value) -> Messaggio {
    let mut v = v.clone();
    if let Some(o) = v.as_object_mut() { for k in ["category", "spam", "attachments"] { if o.get(k).is_some_and(Value::is_null) { o.remove(k); } } }
    Messaggio { rif: r.clone(), ..serde_json::from_value(v).unwrap_or_default() }
}

#[cfg(test)]
mod prove {
    use super::*;
    fn m(uid: i64) -> Messaggio { Messaggio { rif: Rif { account_id: "c".into(), folder: "INBOX".into(), uid, uid_validity: "1".into() }, arrived: uid, subject: format!("n{uid}"), message_id: format!("<{uid}>"), ..Default::default() } }
    fn p(l: &[i64], cursore: Option<&str>) -> Pagina { Pagina { messages: l.iter().map(|n| m(*n)).collect(), cursor: cursore.map(Into::into), ..Default::default() } }
    fn uid(x: &Posta) -> Vec<i64> { x.messaggi.iter().map(|m| m.rif.uid).collect() }
    fn posta() -> Posta { let mut x = Posta { caselle: vec![Casella { id: "c".into(), email: "io@example.com".into(), cartelle: vec![Cartella { path: "INBOX".into(), selectable: true, unread: Some(5), ..Default::default() }], ..Default::default() }], ..Default::default() }; x.prima_pagina(p(&[9, 8, 7], Some("a"))); x }
    #[test]
    fn come_si_chiede() {
        assert_eq!(Dove::default().chiesta(None, true, false, false), "api/messages?quick=1");
        let d = Dove { cerca: "da:anna x".into(), ..Dove::di(Some("c 1"), "INBOX") };
        assert_eq!(d.chiesta(Some("z="), false, false, false), "api/messages?accountId=c%201&folder=INBOX&cursor=z%3D&q=da%3Aanna%20x&fast=1");
        assert_eq!(Dove::di(None, STELLE).chiesta(None, false, true, true), "api/messages?folder=%5CFlagged&fresh=1");
    }
    #[test]
    fn pagine() {
        let mut x = posta();
        x.altra_pagina(p(&[7, 5, 4], Some("b")));
        assert_eq!(uid(&x), [9, 8, 7, 5, 4]);
        // One arrived and one left; what was further down stays, with its cursor.
        x.prima_pagina(p(&[10, 9, 7], Some("a")));
        assert_eq!((uid(&x), x.cursore.as_deref()), (vec![10, 9, 7, 5, 4], Some("b")));
        x.prima_pagina(Pagina { reset: true, ..p(&[2, 1], None) });
        assert_eq!((uid(&x), x.cursore.as_deref()), (vec![2, 1], None));
    }
    #[test]
    fn subito_e_indietro() {
        let mut x = posta();
        let via = x.subito(&[m(8).rif], &json!({"type": "archive"}));
        assert_eq!((uid(&x), x.da_leggere()), (vec![9, 7], 4));
        x.torna(via);
        assert_eq!(uid(&x), [9, 8, 7]);
        let via = x.subito(&[m(8).rif], &json!({"type": "delete"}));
        x.vai(Dove::di(Some("c"), "Altro"));
        x.torna(via);
        assert!(x.messaggi.is_empty());
    }
    #[test]
    fn letti_restano_col_filtro() {
        let mut x = posta();
        x.dove.non_letti = true;
        x.subito(&[m(8).rif], &json!({"type": "seen", "value": true}));
        x.prima_pagina(p(&[9, 7], None));
        assert_eq!(uid(&x), [9, 8, 7]);
        assert!(x.messaggi[1].seen);
    }
    #[test]
    fn cosa_si_tocca() {
        let r = vec![Riga { capo: m(3), filo: vec![], membri: vec![m(3), Messaggio { seen: true, flagged: true, ..m(2) }] }];
        let u = |l: Vec<Rif>| l.iter().map(|r| r.uid).collect::<Vec<_>>();
        assert_eq!((u(da_segnare(&r, true)), u(da_segnare(&r, false)), u(da_stellare(&r, true)), u(da_stellare(&r, false)), u(tutti(&r))), (vec![3], vec![3], vec![3], vec![2], vec![3, 2]));
    }
    #[test]
    fn dagli_avvisi() {
        let m = da_avviso("/mail/abc/Lavoro%2FAltro?open=abc.12.7").unwrap();
        assert_eq!((m.una, m.cartella.as_str(), m.quale), (true, "Lavoro/Altro", Some(("abc".into(), "12".into(), 7))));
        let m = da_avviso("/?open=abc.12.7").unwrap();
        assert_eq!((m.una, m.cartella.as_str(), m.quale.is_some()), (false, "INBOX", true));
        assert!(da_avviso("/?settings=sicurezza").unwrap().impostazioni);
        assert!(da_avviso("https://altro.example/?open=a.1.1").is_none() && da_avviso("//altro/?open=a.1.1").is_none());
        assert!(da_avviso("/?open=a.1.x").unwrap().quale.is_none());
    }
    #[test]
    fn da_quello_aperto() {
        let r = Rif { account_id: "a".into(), folder: "INBOX".into(), uid: 3, uid_validity: "1".into() };
        let m = da_letto(&r, &json!({"accountId": "x", "folder": "y", "uid": 9, "uidValidity": "2", "subject": "Ciao", "from": [{"name": "Ida", "address": "ida@example.com"}], "to": [], "date": "2026-01-01T00:00:00Z", "messageId": null, "inReplyTo": null, "references": [], "seen": true, "category": null}));
        assert_eq!((m.rif, m.subject.as_str(), m.from[0].vista(), m.seen), (r, "Ciao", "Ida", true));
    }
}

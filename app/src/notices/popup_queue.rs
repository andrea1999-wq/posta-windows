//! What Posta's own notifications say and how they are grouped, without windows: the messages waiting, their lines and cards.
use crate::{
    NoticeCard, NoticeLine,
    app::model,
    conversations::MailRef,
    popups::{BY_NOTHING, BY_SENDER, SIMPLE},
    state::{self, Mailbox},
    store::Settings,
    themes,
};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
    time::Duration,
};

/// More than these waiting on the screen help nobody.
pub const MOST: usize = 100;

/// One message to announce. Without `mail` there's nothing to act upon: a summary, a new sign-in, an update.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub tag: String,
    pub who: String,
    pub subject: String,
    pub body: String,
    pub url: String,
    /** Address of the mailbox, if the server said it. */
    pub account: String,
    pub mail: Option<MailRef>,
    /** The meeting this reminder is about. */
    pub join: String,
    /** Made up, for trying out. */
    pub sample: bool,
}
impl Item {
    fn of(v: &Value, account: &str) -> Item {
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let (body, url) = (s("body"), s("url"));
        // Two lines: the subject, then how the text starts. In a summary, all of them are one text.
        let mail = state::from_notification(&url).and_then(|m| {
            let (account_id, uid_validity, uid) = m.which?;
            Some(MailRef { account_id, folder: m.mail_folder, uid, uid_validity })
        });
        let (subject, body) = match (&mail, body.split_once('\n')) {
            (Some(_), Some((a, b))) => (a.to_string(), b.to_string()),
            (None, Some(_)) => (String::new(), body),
            _ => (body, String::new()),
        };
        let who = Some(s("title")).filter(|t| !t.is_empty()).unwrap_or_else(|| tr!("Nuova posta"));
        let body = if mail.is_some() { own_words(&body) } else { body.trim().into() };
        Item {
            tag: Some(s("tag")).filter(|t| !t.is_empty()).unwrap_or_else(|| url.clone()),
            who,
            subject: subject.trim().into(),
            body,
            url,
            account: account.into(),
            mail,
            join: if v["event"] == true { s("join") } else { String::new() },
            sample: false,
        }
    }
}
/// Where the message quoted in a reply begins: "Il … ha scritto:" and the like with a date in it, Outlook's headers, the lines with ">".
pub static QUOTED: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(concat!(
        r"(?is)(?:^|\s)(?:il|on|am|le|el|op)\s.{0,250}?\d.{0,250}?(?:ha scritto|wrote|a écrit|escribió|schreef|schrieb[^:\n]{0,150})\s*:",
        r"|(?im)-{2,}\s*(?:original message|messaggio originale|ursprüngliche nachricht)\s*-{2,}",
        r"|(?is)(?:^|\s)(?:da|from|von):\s.{0,250}?\s(?:inviato|sent|gesendet):",
        r"|(?m)^\s*>"
    ))
    .expect("regola delle citazioni")
});
/// Only what was written in this message: in a reply the server's text goes on with the one quoted, which says nothing new.
pub fn own_words(t: &str) -> String {
    let own = QUOTED.find(t).map_or(t, |m| &t[..m.start()]).trim();
    // All quote: better that than nothing.
    if own.is_empty() { t.trim() } else { own }.into()
}
/// What the server sent: when several messages come together it also gives them one by one, and only then the summary isn't needed.
pub fn single(d: &Value) -> Vec<Value> {
    match d["items"].as_array() {
        Some(l) if !l.is_empty() => l.clone(),
        _ => vec![d.clone()],
    }
}
pub fn read(d: &Value) -> Vec<Item> {
    let account = d["account"].as_str().unwrap_or("");
    single(d).iter().map(|v| Item::of(v, account)).collect()
}

/// How they were chosen to look, on this computer.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub full: bool,
    pub by: String,
    pub rows: usize,
    pub place: u32,
    /** None: until closed. */
    pub lasts: Option<Duration>,
    pub wait: bool,
}
impl Look {
    pub fn of(i: &Settings) -> Look {
        Look {
            full: i.notice_style != SIMPLE,
            by: i.notice_groups.clone(),
            rows: i.notice_rows.max(1) as usize,
            place: i.notice_place,
            lasts: (!i.notice_stays).then(|| Duration::from_secs(i.notice_seconds as u64)),
            wait: i.notice_waits,
        }
    }
}

#[derive(Default)]
pub struct Queue {
    /** The latest first. */
    pub items: Vec<Item>,
    pub chosen: Option<String>,
    pub asks: Option<String>,
    pub waiting: HashSet<String>,
    pub errors: HashMap<String, String>,
    /** Groups shown whole. */
    pub spread: HashSet<String>,
}
impl Queue {
    pub fn add(&mut self, i: Item) {
        self.items.retain(|x| x.tag != i.tag);
        self.items.insert(0, i);
        self.items.truncate(MOST)
    }
    pub fn remove(&mut self, tag: &str) {
        self.items.retain(|x| x.tag != tag);
        self.waiting.remove(tag);
        self.errors.remove(tag);
        for x in [&mut self.chosen, &mut self.asks] {
            if x.as_deref() == Some(tag) {
                *x = None
            }
        }
    }
    pub fn find(&self, tag: &str) -> Option<&Item> {
        self.items.iter().find(|x| x.tag == tag)
    }
    fn mailbox<'a>(i: &Item, l: &'a [Mailbox]) -> Option<&'a Mailbox> {
        l.iter().find(|c| {
            i.mail.as_ref().is_some_and(|m| m.account_id == c.id)
                || i.mail.is_none() && !i.account.is_empty() && c.email.eq_ignore_ascii_case(&i.account)
        })
    }
    fn key(i: &Item, by: &str, l: &[Mailbox]) -> String {
        match by {
            BY_NOTHING => format!("una {}", i.tag),
            BY_SENDER => format!("da {}", i.who.to_lowercase()),
            _ => format!("in {}", Self::mailbox(i, l).map_or("", |c| c.id.as_str())),
        }
    }
    /// The groups, the one with the latest message first.
    fn groups(&self, by: &str, l: &[Mailbox]) -> Vec<(String, Vec<&Item>)> {
        let mut o: Vec<(String, Vec<&Item>)> = vec![];
        for i in &self.items {
            let k = Self::key(i, by, l);
            match o.iter_mut().find(|x| x.0 == k) {
                Some(x) => x.1.push(i),
                None => o.push((k, vec![i])),
            }
        }
        o
    }
    pub fn close(&mut self, key: &str, by: &str, l: &[Mailbox]) {
        let v: Vec<String> = self.items.iter().filter(|i| Self::key(i, by, l) == key).map(|i| i.tag.clone()).collect();
        for t in v {
            self.remove(&t)
        }
    }
    pub fn cards(&self, look: &Look, l: &[Mailbox]) -> Vec<NoticeCard> {
        self.groups(&look.by, l)
            .into_iter()
            .map(|(key, v)| {
                let (alone, by_sender) = (v.len() == 1, look.by == BY_SENDER);
                let first = Self::mailbox(v[0], l);
                let colours = |c: Option<&Mailbox>| {
                    let t = c.map_or(themes::rgb(themes::TINTS[0].1), |c| themes::from_text(&c.color));
                    (t, themes::ink(t))
                };
                let (tint, ink) = colours(first);
                let shown = if self.spread.contains(&key) { v.len() } else { look.rows.min(v.len()) };
                let lines = v[..shown]
                    .iter()
                    .map(|i| {
                        let c = Self::mailbox(i, l);
                        let (tint, ink) = colours(c);
                        let is = |x: &Option<String>| x.as_deref() == Some(i.tag.as_str());
                        NoticeLine {
                            id: i.tag.as_str().into(),
                            who: i.who.as_str().into(),
                            subject_line: i.subject.as_str().into(),
                            body: i.body.as_str().into(),
                            place: if by_sender { c.map_or("", |c| c.view()).into() } else { "".into() },
                            tint,
                            ink,
                            lit: is(&self.chosen),
                            asks: is(&self.asks),
                            waiting: self.waiting.contains(&i.tag),
                            error: self.errors.get(&i.tag).cloned().unwrap_or_default().into(),
                            mail: i.mail.is_some(),
                            join: !i.join.is_empty(),
                        }
                    })
                    .collect();
                let how_many = if alone { String::new() } else { tr!("{0} nuove", v.len()) };
                // By sender and alone, the card says who once: above there's the mailbox, as always.
                let sender = by_sender && !alone;
                let heading =
                    if sender { v[0].who.clone() } else { first.map_or("Posta".into(), |c| c.view().to_string()) };
                let hint = if alone {
                    first.filter(|c| c.view() != c.email).map_or(String::new(), |c| c.email.clone())
                } else {
                    how_many
                };
                NoticeCard {
                    key: key.into(),
                    initials: themes::initials(&heading).into(),
                    heading: heading.into(),
                    hint: hint.into(),
                    glyph: if sender {
                        "".into()
                    } else {
                        first
                            .map_or("i_bell", |c| if c.logo.is_empty() { "i_mailboxes" } else { c.logo.as_str() })
                            .into()
                    },
                    tint,
                    ink,
                    full: look.full,
                    alone,
                    rest: (v.len() - shown) as i32,
                    lines: model(lines),
                }
            })
            .collect()
    }
}

// ---- the preview and the samples ----

/// Made-up messages in the user's own mailboxes, so the colours are the real ones; what they show is what the server would send.
pub fn samples(l: &[Mailbox], content: &str) -> Vec<Item> {
    let one = |n: usize, m: usize, who: &str, subject: String, body: String| {
        let c = &l[m % l.len()];
        let mail =
            MailRef { account_id: c.id.clone(), folder: "INBOX".into(), uid: n as i64, uid_validity: "0".into() };
        let base = Item {
            tag: format!("prova:{n}"),
            account: c.email.clone(),
            mail: Some(mail),
            sample: true,
            ..Default::default()
        };
        if content == "minimal" {
            Item { who: tr!("Nuovo messaggio"), subject: c.view().into(), ..base }
        } else {
            Item { who: who.into(), subject, body: if content == "preview" { body } else { String::new() }, ..base }
        }
    };
    vec![
        one(
            1,
            1,
            "Banca Esempio",
            tr!("Il tuo estratto conto"),
            tr!(
                "È disponibile l’estratto conto di dicembre. Lo trovi nella tua area riservata, insieme a quelli dei mesi scorsi."
            ),
        ),
        one(
            2,
            0,
            "Marco Galli",
            tr!("Riunione di giovedì"),
            tr!("Ti va bene spostarla alle 15? La sala grande è libera fino a sera."),
        ),
        one(3, 0, "Ida Neri", tr!("Foto del viaggio"), tr!("Ne ho scelte una ventina, dimmi quali vuoi stampare.")),
        one(
            4,
            0,
            "Ida Neri",
            tr!("Preventivo"),
            tr!(
                "Ciao, ti mando il preventivo di cui parlavamo ieri. Dagli un’occhiata quando puoi e fammi sapere se c’è qualcosa da cambiare."
            ),
        ),
    ]
}
pub fn boxes(l: &[Mailbox]) -> Vec<Mailbox> {
    if !l.is_empty() {
        return l.to_vec();
    }
    [("Casa", "casa@example.com", "#0a64f0"), ("Lavoro", "lavoro@example.com", "#c2570c")]
        .map(|(n, e, c)| Mailbox {
            id: n.into(),
            name: n.into(),
            email: e.into(),
            color: c.into(),
            ..Default::default()
        })
        .into()
}
pub fn body_text(i: &Item) -> String {
    if i.subject.is_empty() || i.body.is_empty() {
        format!("{}{}", i.subject, i.body)
    } else {
        format!("{}\n{}", i.subject, i.body)
    }
}

// ---- arriving and leaving ----

#[cfg(test)]
mod tests {
    use super::*;
    use crate::popups::BY_MAILBOX;
    use serde_json::json;
    use slint::Model;
    #[test]
    fn only_what_was_written() {
        for (t, own) in [
            ("Ok Il lun 28 dic 2026, 19:19 Marco Galli <v@example.com> ha scritto:", "Ok"),
            (
                "Va bene, ci sentiamo.\nIl giorno mer 3 gen 2026 alle ore 10:02 Ida Neri\n<ida@example.org> ha scritto:\n> Ci sei?",
                "Va bene, ci sentiamo.",
            ),
            ("Sure! On Mon, Dec 28, 2026 at 7:19 PM Ida <ida@example.org> wrote: > hi", "Sure!"),
            ("Ja. Am Mo., 28. Dez. 2026 um 19:19 Uhr schrieb Ida <ida@example.org>:", "Ja."),
            ("Ricevuto -----Messaggio originale----- Da: Ida", "Ricevuto"),
            ("Grazie Da: Ida Neri <ida@example.org> Inviato: lunedì 28 dicembre 2026 19:19 A: me", "Grazie"),
            ("sì\n> la tua domanda", "sì"),
            // Nothing quoted, or nothing else: as it is.
            ("Il pacco è in consegna oggi tra le 14 e le 18.", "Il pacco è in consegna oggi tra le 14 e le 18."),
            ("Il libro che ha scritto: bello", "Il libro che ha scritto: bello"),
            ("On Mon, Dec 28, 2026 Ida wrote: hi", "On Mon, Dec 28, 2026 Ida wrote: hi"),
        ] {
            assert_eq!(own_words(t), own, "{t}")
        }
        let v = json!({
            "title": "Marco",
            "body": "Re: Ok\nOk Il lun 28 dic 2026, 19:19 Marco <v@example.com> ha scritto:",
            "tag": "Casa:1",
            "url": "/?open=Casa.7.1",
        });
        assert_eq!((read(&v)[0].subject.as_str(), read(&v)[0].body.as_str()), ("Re: Ok", "Ok"));
    }
    fn mailboxes() -> Vec<Mailbox> {
        boxes(&[])
    }
    fn look(by: &str) -> Look {
        Look { full: true, by: by.into(), rows: 2, place: 5, lasts: None, wait: true }
    }
    fn mail(n: i64, mailbox: &str, who: &str) -> Value {
        json!({
            "title": who,
            "body": format!("Oggetto {n}\nTesto {n}"),
            "tag": format!("{mailbox}:{n}"),
            "url": format!("/?open={mailbox}.7.{n}"),
        })
    }
    fn queue() -> Queue {
        let mut q = Queue::default();
        for v in [mail(1, "Casa", "Ida"), mail(2, "Lavoro", "Ida"), mail(3, "Casa", "Marco"), mail(4, "Casa", "Ada")] {
            for i in read(&v) {
                q.add(i)
            }
        }
        q
    }
    #[test]
    fn what_the_server_sends() {
        let i = &read(&mail(12, "Casa", "Ida"))[0];
        assert_eq!((i.who.as_str(), i.subject.as_str(), i.body.as_str()), ("Ida", "Oggetto 12", "Testo 12"));
        assert_eq!(
            i.mail,
            Some(MailRef { account_id: "Casa".into(), folder: "INBOX".into(), uid: 12, uid_validity: "7".into() })
        );
        assert_eq!(body_text(i), "Oggetto 12\nTesto 12");
        // Several together: one by one. From an older server only the summary, whole and with nothing to act upon.
        let mut v = json!({
            "title": "2 nuovi messaggi in Casa",
            "body": "Ida: a\nMarco: b",
            "tag": "Casa:batch",
            "url": "/",
            "account": "casa@example.com",
            "items": [mail(1, "Casa", "Ida"), mail(2, "Casa", "Marco")],
        });
        assert_eq!(read(&v).iter().map(|i| i.tag.as_str()).collect::<Vec<_>>(), ["Casa:1", "Casa:2"]);
        v["items"] = json!([]);
        let i = &read(&v)[0];
        assert_eq!((i.mail.is_none(), i.subject.as_str(), i.body.as_str()), (true, "", "Ida: a\nMarco: b"));
        assert_eq!(Queue::mailbox(i, &mailboxes()).map(|c| c.id.as_str()), Some("Casa"));
        let i = &read(&json!({
            "title": "Riunione",
            "body": "Fra 30 minuti · 11:00",
            "tag": "evento:c:u",
            "url": "/calendar?day=2026-07-02",
            "event": true,
            "join": "https://meet.example.com/x",
        }))[0];
        assert_eq!((i.join.as_str(), i.mail.is_none()), ("https://meet.example.com/x", true));
        assert!(
            read(&json!({
                "title": "Nuovo accesso",
                "body": "da qui",
                "tag": "sicurezza:login",
                "url": "/?settings=sicurezza",
            }))[0]
                .mail
                .is_none()
        );
    }
    #[test]
    fn grouped_as_chosen() {
        let (q, l) = (queue(), mailboxes());
        let keys = |by: &str| {
            q.groups(by, &l)
                .into_iter()
                .map(|(k, v)| (k, v.iter().map(|i| i.mail.as_ref().unwrap().uid).collect::<Vec<_>>()))
                .collect::<Vec<_>>()
        };
        assert_eq!(keys(BY_MAILBOX), [("in Casa".into(), vec![4, 3, 1]), ("in Lavoro".into(), vec![2])]);
        assert_eq!(
            keys(BY_SENDER),
            [("da ada".into(), vec![4]), ("da marco".into(), vec![3]), ("da ida".into(), vec![2, 1])]
        );
        assert_eq!(keys(BY_NOTHING).len(), 4);
    }
    #[test]
    fn cards_have_the_colour_of_the_mailbox() {
        let (mut q, l) = (queue(), mailboxes());
        let c = q.cards(&look(BY_MAILBOX), &l);
        assert_eq!((c[0].heading.as_str(), c[0].alone, c[0].rest, c[0].lines.row_count()), ("Casa", false, 1, 2));
        assert_eq!(
            (c[1].tint, c[1].alone, c[1].hint.as_str()),
            (themes::from_text("#c2570c"), true, "lavoro@example.com")
        );
        // By sender, every line keeps the colour and the name of its own mailbox.
        let c = q.cards(&look(BY_SENDER), &l);
        let two: Vec<_> = c[2].lines.iter().map(|x| (x.place.to_string(), x.tint)).collect();
        assert_eq!(
            two,
            [("Lavoro".to_string(), themes::from_text("#c2570c")), ("Casa".to_string(), themes::from_text("#0a64f0"))]
        );
        q.spread.insert("in Casa".into());
        assert_eq!(q.cards(&look(BY_MAILBOX), &l)[0].rest, 0);
        q.close("in Casa", BY_MAILBOX, &l);
        assert_eq!(q.items.len(), 1);
    }
    #[test]
    fn the_same_one_is_not_repeated() {
        let mut q = queue();
        q.chosen = Some("Casa:1".into());
        q.asks = q.chosen.clone();
        q.add(read(&mail(1, "Casa", "Ida")).remove(0));
        assert_eq!((q.items.len(), q.items[0].tag.as_str()), (4, "Casa:1"));
        q.remove("Casa:1");
        assert!(q.items.len() == 3 && q.chosen.is_none() && q.asks.is_none());
    }
    #[test]
    fn samples_show_what_was_chosen() {
        let l = mailboxes();
        assert!(samples(&l, "preview").iter().all(|i| !i.body.is_empty() && i.sample));
        assert!(samples(&l, "full").iter().all(|i| i.body.is_empty() && !i.subject.is_empty()));
        assert!(samples(&l, "minimal").iter().all(|i| i.who == tr!("Nuovo messaggio")));
    }
}

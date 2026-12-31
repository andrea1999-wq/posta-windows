//! Folders, filters and searches among the copy, as web/src/offline/search.ts: what the server does with the real mail.
use crate::{
    conversations::{Message, Person},
    dates,
    filters::{self, Filter, fold},
    state::{Mail, Where},
};
use chrono::{Local, NaiveDate, TimeZone};

pub fn when(m: &Message) -> i64 {
    dates::instant(&m.date).unwrap_or(m.arrived)
}
/// 2026-12-01, 1/12/2026 or 1.12.26.
pub fn day_of(t: &str) -> Option<i64> {
    let n: Vec<u32> = t.split(['-', '/', '.']).map(|x| x.parse().ok()).collect::<Option<_>>()?;
    let [a, b, c] = n[..] else { return None };
    let (y, d) = if a > 99 { (a, c) } else { (if c < 100 { c + 2000 } else { c }, a) };
    Local
        .from_local_datetime(&NaiveDate::from_ymd_opt(y as i32, b, d)?.and_hms_opt(0, 0, 0)?)
        .earliest()
        .map(|t| t.timestamp_millis())
}
fn people(l: &[Person]) -> String {
    fold(&l.iter().map(|p| format!("{} {}", p.name, p.address)).collect::<Vec<_>>().join(" "))
}

/// The messages of a view, newest first, and the rest of the conversations. `text`: a message's own words, for searching.
pub fn pick(
    rows: Vec<Message>,
    mail: &Mail,
    place: &Where,
    text: impl Fn(&Message) -> String,
) -> (Vec<Message>, Vec<Message>) {
    let (usage, search) = (place.usage(mail), &place.search);
    let of = |m: &Message| mail.usage(&m.mail_ref.account_id, &m.mail_ref.folder).to_string();
    let in_view = |m: &Message| match &place.mailbox {
        Some(c) => m.mail_ref.account_id == *c && m.mail_ref.folder == place.mail_folder,
        None => match usage {
            "flagged" => m.flagged,
            "inbox" => m.mail_ref.folder == "INBOX",
            "topic" => m.topic.as_deref() == place.mail_folder.strip_prefix(crate::state::TOPIC),
            u => of(m) == u,
        },
    };
    let value = |f: Filter| f.value(search).map(|v| fold(&v));
    let words = fold(&filters::ALL.iter().fold(search.clone(), |q, f| f.without(&q)));
    let words: Vec<&str> = words.split_whitespace().map(|w| w.trim_matches('"')).filter(|w| !w.is_empty()).collect();
    let (from, to, subject, mailbox) =
        (value(Filter::From), value(Filter::A), value(Filter::Subject), value(Filter::Mailbox));
    let (after, before) =
        (value(Filter::After).and_then(|d| day_of(&d)), value(Filter::Before).and_then(|d| day_of(&d)));
    let (unread, starred, attached) = (
        place.unread_only || value(Filter::UnreadOnly).is_some(),
        value(Filter::Star).is_some(),
        value(Filter::Attachments).is_some(),
    );
    let matches = |m: &Message| {
        if unread && m.seen || starred && !m.flagged || attached && !m.has_attachments {
            return false;
        }
        if mailbox.as_ref().is_some_and(|x| {
            !mail
                .mailboxes
                .iter()
                .any(|c| c.id == m.mail_ref.account_id && fold(&format!("{} {}", c.name, c.email)).contains(x))
        }) {
            return false;
        }
        if from.as_ref().is_some_and(|x| !people(&m.from).contains(x))
            || to.as_ref().is_some_and(|x| !people(&m.to).contains(x))
            || subject.as_ref().is_some_and(|x| !fold(&m.subject).contains(x))
        {
            return false;
        }
        if after.is_some_and(|t| when(m) < t) || before.is_some_and(|t| when(m) >= t) {
            return false;
        }
        let near = format!("{} {} {}", fold(&format!("{} {}", m.subject, m.snippet)), people(&m.from), people(&m.to));
        let missing: Vec<&&str> = words.iter().filter(|w| !near.contains(**w)).collect();
        missing.is_empty() || {
            let body = fold(&text(m));
            missing.iter().all(|w| body.contains(**w))
        }
    };
    let (mut here, mut others): (Vec<_>, Vec<_>) = rows.into_iter().partition(|m| in_view(m) && matches(m));
    others.retain(|m| !matches!(of(m).as_str(), "trash" | "junk" | "drafts"));
    here.sort_by_key(|m| (-m.arrived, -m.mail_ref.uid));
    (here, others)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        conversations::MailRef,
        state::{Folder, Mailbox, SENT, STARS},
    };
    fn mail() -> Mail {
        let f =
            |p: &str, u: Option<&str>| Folder { path: p.into(), special_use: u.map(Into::into), ..Default::default() };
        Mail {
            mailboxes: vec![Mailbox {
                id: "c".into(),
                name: "Casa".into(),
                email: "io@example.com".into(),
                folders: vec![f("INBOX", None), f("Sent", Some("sent")), f("Trash", Some("trash"))],
                ..Default::default()
            }],
            ..Default::default()
        }
    }
    fn m(uid: i64, folder: &str, subject: &str) -> Message {
        Message {
            mail_ref: MailRef { account_id: "c".into(), folder: folder.into(), uid, uid_validity: "1".into() },
            arrived: uid * 86_400_000,
            subject: subject.into(),
            from: vec![Person { name: "Niccolò".into(), address: "n@example.org".into(), photo: None }],
            ..Default::default()
        }
    }
    fn found(place: Where) -> Vec<i64> {
        let l = vec![
            m(1, "INBOX", "Fattura"),
            Message { seen: true, flagged: true, ..m(2, "INBOX", "Ciao") },
            m(3, "Sent", "Re: Ciao"),
            m(4, "Trash", "Ciao"),
        ];
        let (here, others) =
            pick(l, &mail(), &place, |m| if m.mail_ref.uid == 2 { "parola nascosta".into() } else { String::new() });
        assert!(others.iter().all(|m| m.mail_ref.folder != "Trash"));
        here.iter().map(|m| m.mail_ref.uid).collect()
    }
    #[test]
    fn views() {
        assert_eq!(
            (
                found(Where::default()),
                found(Where::of(None, STARS)),
                found(Where::of(None, SENT)),
                found(Where::of(Some("c"), "Trash"))
            ),
            (vec![2, 1], vec![2], vec![3], vec![4])
        );
        assert_eq!(found(Where { unread_only: true, ..Default::default() }), [1]);
    }
    #[test]
    fn searches() {
        let q = |t: &str| found(Where { search: t.into(), ..Default::default() });
        assert_eq!((q("FATTURA"), q("niccolo ciao"), q("nascosta"), q("altro")), (vec![1], vec![2], vec![2], vec![]));
        assert_eq!(
            (
                q("da:example.org oggetto:fatt"),
                q("è:nonletto"),
                q("casella:casa ciao"),
                q("casella:lavoro"),
                q("dopo:1970-01-03")
            ),
            (vec![1], vec![1], vec![2], vec![], vec![2])
        );
    }
    #[test]
    fn days() {
        assert_eq!(
            (day_of("2026-12-01"), day_of("1.12.26"), day_of("31/2/2026"), day_of("ieri")),
            (day_of("1/12/2026"), day_of("2026-12-1"), None, None)
        );
        assert!(day_of("2026-12-01").is_some())
    }
}

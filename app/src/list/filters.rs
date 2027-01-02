//! The filters typed in the search ("da:anna@example.com oggetto:ciao"), in the three languages together: as
//! webui/web/src/list/filters.ts. The server reads them; here they only become buttons.
use regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Filter {
    From,
    A,
    Subject,
    Attachments,
    UnreadOnly,
    Star,
    After,
    Before,
    Mailbox,
}
pub const ALL: [Filter; 9] = [
    Filter::From,
    Filter::A,
    Filter::Subject,
    Filter::Attachments,
    Filter::UnreadOnly,
    Filter::Star,
    Filter::After,
    Filter::Before,
    Filter::Mailbox,
];
const FROM: &str = "da|from|von|mittente|sender|absender";
const A: &str = "a|to|an|destinatario|recipient|empfänger";
const MAILBOX: &str = "casella|account|mailbox|postfach|konto";
const STATE: &str = "è|e|is|ist";
/// Keys, fixed values, and how each is written in the three languages.
fn words(f: Filter) -> (&'static str, Option<&'static str>, [&'static str; 3]) {
    match f {
        Filter::From => (FROM, None, ["da:", "from:", "von:"]),
        Filter::A => (A, None, ["a:", "to:", "an:"]),
        Filter::Subject => ("oggetto|subject|betreff", None, ["oggetto:", "subject:", "betreff:"]),
        Filter::Attachments => (
            "ha|con|has|with|hat|mit",
            Some("allegat[oi]|attachments?|anhang|anhänge"),
            ["ha:allegato", "has:attachment", "hat:anhang"],
        ),
        Filter::UnreadOnly => {
            (STATE, Some("non-?lett[oaie]|da-?leggere|unread|ungelesen"), ["è:nonletto", "is:unread", "ist:ungelesen"])
        }
        Filter::Star => (
            STATE,
            Some("contrassegnat[oaie]|stella|importante|starred|flagged|important|markiert|wichtig"),
            ["è:contrassegnata", "is:starred", "ist:markiert"],
        ),
        Filter::After => ("dopo|after|since|nach|seit", None, ["dopo:", "after:", "nach:"]),
        Filter::Before => ("prima|before|vor", None, ["prima:", "before:", "vor:"]),
        Filter::Mailbox => (MAILBOX, None, ["casella:", "mailbox:", "postfach:"]),
    }
}
static SEARCH: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    ALL.iter()
        .map(|f| {
            let (k, v, _) = words(*f);
            // No look-ahead here: what follows a fixed value is caught and put back.
            Regex::new(&match v {
                Some(v) => format!(r"(?i)(^|\s)(?:{k})\s*:\s*({v})(\s|$)"),
                None => format!(r#"(?i)(^|\s)(?:{k})\s*:\s*("[^"]*"?|[^\s"]+)()"#),
            })
            .expect("filtro")
        })
        .collect()
});
static PERSON: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r#"(?i)(^|\s)({FROM}|{A}|cc)(\s*:\s*)"?([^\s":]*)$"#)).expect("persona"));
/// A filter with nothing after it yet: "da:". Left there it would swallow the new one.
static HALFWAY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"(?i)(^|\s)(?:{})\s*:\s*$",
        ALL.iter().map(|f| words(*f)).filter(|w| w.1.is_none()).map(|w| w.0).collect::<Vec<_>>().join("|")
    ))
    .expect("a metà")
});
static CHOICE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r#"(?i)(^|\s)({MAILBOX})(\s*:\s*)"?([^\s":]*)$"#)).expect("casella"));

impl Filter {
    fn search(self) -> &'static Regex {
        &SEARCH[self as usize]
    }
    pub fn written(self, language: &str) -> &'static str {
        words(self).2[match language {
            "en" => 1,
            "de" => 2,
            _ => 0,
        }]
    }
    /// What it's set to.
    pub fn value(self, q: &str) -> Option<String> {
        self.search().captures(q).map(|c| c[2].replace('"', "").trim().to_string()).filter(|v| !v.is_empty())
    }
    pub fn without(self, q: &str) -> String {
        self.search().replace(q, "$1$3").split_whitespace().collect::<Vec<_>>().join(" ")
    }
    /// With an empty value it's left to be completed.
    pub fn with(self, q: &str, language: &str, value: &str) -> String {
        let v = if value.contains(' ') { format!("\"{value}\"") } else { value.into() };
        format!("{} {}{v}", self.without(&HALFWAY.replace(q, "$1")), self.written(language)).trim().to_string()
    }
}
/// "dopo:" set to a day later than "prima:": no message can match.
pub fn dates_reversed(q: &str) -> bool {
    let day = |f: Filter| f.value(q).and_then(|d| crate::search::day_of(&d));
    matches!((day(Filter::After), day(Filter::Before)), (Some(after), Some(before)) if after > before)
}
/// The same search with the two days exchanged.
pub fn dates_swapped(q: &str, language: &str) -> String {
    let day = |f: Filter| f.value(q).unwrap_or_default();
    let q = Filter::After.with(q, language, &day(Filter::Before));
    Filter::Before.with(&q, language, &day(Filter::After))
}
/// What is being typed, for the suggestions, and whether it's the person after "da:".
pub fn typing(q: &str) -> (String, bool) {
    match PERSON.captures(q) {
        Some(c) => (c[4].to_string(), true),
        None => (q.trim().to_string(), false),
    }
}
/// A contact was chosen: it completes the filter being typed, or becomes the search.
pub fn with_person(q: &str, addr: &str) -> String {
    match PERSON.captures(q) {
        Some(c) => format!("{}{}{}:{addr}", &q[..c.get(0).unwrap().start()], &c[1], &c[2]),
        None => addr.into(),
    }
}
/// What is written after "casella:" while choosing one.
pub fn choosing(q: &str) -> Option<String> {
    CHOICE.captures(q).map(|c| c[4].to_string())
}
/// The mailbox was chosen. The space after it ends the choice: one goes on with the rest of the search.
pub fn with_mailbox(q: &str, addr: &str) -> String {
    match CHOICE.captures(q) {
        Some(c) => format!("{}{}{}:{addr} ", &q[..c.get(0).unwrap().start()], &c[1], &c[2]),
        None => q.into(),
    }
}
/// Without accents and capitals.
pub fn fold(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}
/// Latest searches matching what is typed, those that start like it first; all of them when nothing is.
pub fn recents(l: &[String], q: &str, count: usize) -> Vec<String> {
    let t = fold(q.trim());
    if t.is_empty() {
        return l.to_vec();
    }
    let mut o: Vec<&String> = l
        .iter()
        .filter(|x| {
            let x = fold(x);
            x.contains(&t) && x != t
        })
        .collect();
    o.sort_by_key(|x| !fold(x).starts_with(&t));
    o.into_iter().take(count).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn in_three_languages_at_once() {
        for q in ["da: anna@example.com ciao", "from:anna@example.com ciao", "ciao VON:anna@example.com"] {
            assert_eq!(Filter::From.value(q).as_deref(), Some("anna@example.com"), "{q}");
            assert_eq!(Filter::From.without(q), "ciao")
        }
        assert_eq!(Filter::Subject.value("betreff:\"due parole\" x").as_deref(), Some("due parole"));
        for q in ["ha:allegato", "x has:attachment y", "hat:anhänge"] {
            assert!(Filter::Attachments.value(q).is_some(), "{q}")
        }
        assert_eq!(Filter::Attachments.without("x has:attachment y"), "x y");
        assert!(
            Filter::UnreadOnly.value("is:unreadable").is_none()
                && Filter::From.value("moda:x").is_none()
                && Filter::From.value("da:").is_none()
        );
    }
    #[test]
    fn chips_added_and_completed() {
        assert_eq!(Filter::Attachments.with("ciao", "en", ""), "ciao has:attachment");
        assert_eq!(Filter::Subject.with("oggetto:uno x", "it", "due tre"), "x oggetto:\"due tre\"");
        assert_eq!(typing("ciao da:an"), ("an".into(), true));
        assert_eq!(with_person("ciao da:an", "anna@example.com"), "ciao da:anna@example.com");
        assert_eq!((typing(" ciao "), with_person("an", "a@b.it")), (("ciao".into(), false), "a@b.it".into()));
    }
    #[test]
    fn a_single_mailbox() {
        for q in ["casella:casa", "mailbox: casa", "x POSTFACH:casa y"] {
            assert_eq!(Filter::Mailbox.value(q).as_deref(), Some("casa"), "{q}")
        }
        assert_eq!(
            ["x casella:", "casella: la", "casella:lavoro ", "x"].map(choosing),
            [Some("".into()), Some("la".into()), None, None]
        );
        assert_eq!(with_mailbox("x casella:la", "due@example.com"), "x casella:due@example.com ");
        // A filter left halfway gives way to the new one.
        assert_eq!(
            (
                Filter::Mailbox.with("x da: ", "it", ""),
                Filter::From.with("x da:", "it", ""),
                Filter::Mailbox.with("da:anna", "en", "")
            ),
            ("x casella:".into(), "x da:".into(), "da:anna mailbox:".into())
        );
    }
    #[test]
    fn reversed_dates() {
        for q in ["dopo:2027-01-02 prima:2027-01-01", "before:1/1/2027 luce after:2.1.27"] {
            assert!(dates_reversed(q), "{q}")
        }
        for q in [
            "dopo:2027-01-01 prima:2027-01-02",
            "dopo:2027-01-01 prima:2027-01-01",
            "dopo:2027-01-02",
            "dopo:x prima:y",
            "",
        ] {
            assert!(!dates_reversed(q), "{q}")
        }
        let swapped = dates_swapped("luce dopo:2027-01-02 prima:2027-01-01", "it");
        assert_eq!(swapped, "luce dopo:2027-01-01 prima:2027-01-02");
        assert!(!dates_reversed(&swapped));
    }
    #[test]
    fn recent_in_order() {
        let l: Vec<String> = ["la città", "Citta nuova", "altro", "citta"].map(Into::into).into();
        assert_eq!(recents(&l, "città", 5), ["Citta nuova", "la città"]);
        assert_eq!(recents(&l, "", 1).len(), 4);
    }
}

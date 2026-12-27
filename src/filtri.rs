//! The filters typed in the search ("da:anna@example.com oggetto:ciao"), in the three languages together: as
//! webui/web/src/filters.ts. The server reads them; here they only become buttons.
use regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Filtro { Da, A, Oggetto, Allegati, NonLetti, Stella, Dopo, Prima }
pub const TUTTI: [Filtro; 8] = [Filtro::Da, Filtro::A, Filtro::Oggetto, Filtro::Allegati, Filtro::NonLetti, Filtro::Stella, Filtro::Dopo, Filtro::Prima];
const DA: &str = "da|from|von|mittente|sender|absender";
const A: &str = "a|to|an|destinatario|recipient|empfänger";
const STATO: &str = "è|e|is|ist";
/// Keys, fixed values, and how each is written in the three languages.
fn parole(f: Filtro) -> (&'static str, Option<&'static str>, [&'static str; 3]) {
    match f {
        Filtro::Da => (DA, None, ["da:", "from:", "von:"]),
        Filtro::A => (A, None, ["a:", "to:", "an:"]),
        Filtro::Oggetto => ("oggetto|subject|betreff", None, ["oggetto:", "subject:", "betreff:"]),
        Filtro::Allegati => ("ha|con|has|with|hat|mit", Some("allegat[oi]|attachments?|anhang|anhänge"), ["ha:allegato", "has:attachment", "hat:anhang"]),
        Filtro::NonLetti => (STATO, Some("non-?lett[oaie]|da-?leggere|unread|ungelesen"), ["è:nonletto", "is:unread", "ist:ungelesen"]),
        Filtro::Stella => (STATO, Some("contrassegnat[oaie]|stella|importante|starred|flagged|important|markiert|wichtig"), ["è:contrassegnata", "is:starred", "ist:markiert"]),
        Filtro::Dopo => ("dopo|after|since|nach|seit", None, ["dopo:", "after:", "nach:"]),
        Filtro::Prima => ("prima|before|vor", None, ["prima:", "before:", "vor:"]),
    }
}
static CERCA: LazyLock<Vec<Regex>> = LazyLock::new(|| TUTTI.iter().map(|f| {
    let (k, v, _) = parole(*f);
    // No look-ahead here: what follows a fixed value is caught and put back.
    Regex::new(&match v { Some(v) => format!(r"(?i)(^|\s)(?:{k})\s*:\s*({v})(\s|$)"), None => format!(r#"(?i)(^|\s)(?:{k})\s*:\s*("[^"]*"?|[^\s"]+)()"#) }).expect("filtro")
}).collect());
static PERSONA: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r#"(?i)(^|\s)({DA}|{A}|cc)(\s*:\s*)"?([^\s":]*)$"#)).expect("persona"));

impl Filtro {
    fn cerca(self) -> &'static Regex { &CERCA[self as usize] }
    pub fn scritto(self, lingua: &str) -> &'static str { parole(self).2[match lingua { "en" => 1, "de" => 2, _ => 0 }] }
    /// What it's set to.
    pub fn valore(self, q: &str) -> Option<String> { self.cerca().captures(q).map(|c| c[2].replace('"', "").trim().to_string()).filter(|v| !v.is_empty()) }
    pub fn senza(self, q: &str) -> String { self.cerca().replace(q, "$1$3").split_whitespace().collect::<Vec<_>>().join(" ") }
    /// With an empty value it's left to be completed.
    pub fn con(self, q: &str, lingua: &str, valore: &str) -> String {
        let v = if valore.contains(' ') { format!("\"{valore}\"") } else { valore.into() };
        format!("{} {}{v}", self.senza(q), self.scritto(lingua)).trim().to_string()
    }
}
/// What is being typed, for the suggestions, and whether it's the person after "da:".
pub fn scrivendo(q: &str) -> (String, bool) { match PERSONA.captures(q) { Some(c) => (c[4].to_string(), true), None => (q.trim().to_string(), false) } }
/// A contact was chosen: it completes the filter being typed, or becomes the search.
pub fn con_persona(q: &str, indirizzo: &str) -> String { match PERSONA.captures(q) { Some(c) => format!("{}{}{}:{indirizzo}", &q[..c.get(0).unwrap().start()], &c[1], &c[2]), None => indirizzo.into() } }
/// Without accents and capitals.
pub fn piana(s: &str) -> String {
    s.to_lowercase().chars().map(|c| match c { 'à' | 'á' | 'â' | 'ä' | 'ã' => 'a', 'è' | 'é' | 'ê' | 'ë' => 'e', 'ì' | 'í' | 'î' | 'ï' => 'i', 'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o', 'ù' | 'ú' | 'û' | 'ü' => 'u', 'ç' => 'c', 'ñ' => 'n', c => c }).collect()
}
/// Latest searches matching what is typed, those that start like it first; all of them when nothing is.
pub fn recenti(l: &[String], q: &str, quante: usize) -> Vec<String> {
    let t = piana(q.trim());
    if t.is_empty() { return l.to_vec() }
    let mut o: Vec<&String> = l.iter().filter(|x| { let x = piana(x); x.contains(&t) && x != t }).collect();
    o.sort_by_key(|x| !piana(x).starts_with(&t));
    o.into_iter().take(quante).cloned().collect()
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn in_tre_lingue_insieme() {
        for q in ["da: anna@example.com ciao", "from:anna@example.com ciao", "ciao VON:anna@example.com"] { assert_eq!(Filtro::Da.valore(q).as_deref(), Some("anna@example.com"), "{q}"); assert_eq!(Filtro::Da.senza(q), "ciao") }
        assert_eq!(Filtro::Oggetto.valore("betreff:\"due parole\" x").as_deref(), Some("due parole"));
        for q in ["ha:allegato", "x has:attachment y", "hat:anhänge"] { assert!(Filtro::Allegati.valore(q).is_some(), "{q}") }
        assert_eq!(Filtro::Allegati.senza("x has:attachment y"), "x y");
        assert!(Filtro::NonLetti.valore("is:unreadable").is_none() && Filtro::Da.valore("moda:x").is_none() && Filtro::Da.valore("da:").is_none());
    }
    #[test]
    fn si_mettono_e_si_completano() {
        assert_eq!(Filtro::Allegati.con("ciao", "en", ""), "ciao has:attachment");
        assert_eq!(Filtro::Oggetto.con("oggetto:uno x", "it", "due tre"), "x oggetto:\"due tre\"");
        assert_eq!(scrivendo("ciao da:an"), ("an".into(), true));
        assert_eq!(con_persona("ciao da:an", "anna@example.com"), "ciao da:anna@example.com");
        assert_eq!((scrivendo(" ciao "), con_persona("an", "a@b.it")), (("ciao".into(), false), "a@b.it".into()));
    }
    #[test]
    fn recenti_in_ordine() {
        let l: Vec<String> = ["la città", "Citta nuova", "altro", "citta"].map(Into::into).into();
        assert_eq!(recenti(&l, "città", 5), ["Citta nuova", "la città"]);
        assert_eq!(recenti(&l, "", 1).len(), 4);
    }
}

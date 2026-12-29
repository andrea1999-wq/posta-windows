//! A message inside another one: an attached .eml, or the original in a certified mail (PEC) envelope. It's read in the place of the
//! message around it, which comes back with a click. As on the site (Eml.tsx).
use crate::{C, app::App, conversations::{MailRef, Person}, dates, header::{self, Note}, state, themes};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
fn attachments(d: &Value) -> &[Value] { d["attachments"].as_array().map(Vec::as_slice).unwrap_or_default() }
/// As on the server (message.rs).
pub fn is_eml(a: &Value) -> bool { s(a, "mimeType") == "message/rfc822" || s(a, "filename").to_lowercase().ends_with(".eml") }
/// The original message in a certified mail envelope.
pub fn original(d: &Value) -> Option<usize> {
    if !d["pec"].is_object() || d["pec"]["kind"] == "receipt" { return None }
    let l = attachments(d);
    l.iter().position(|a| s(a, "filename").eq_ignore_ascii_case("postacert.eml")).or_else(|| l.iter().position(is_eml))
}
pub fn pec_label(p: &Value) -> String {
    match (s(p, "kind"), s(p, "receipt")) {
        ("message", _) => tr!("Posta certificata (PEC): questo è il messaggio originale, dentro la busta del gestore."),
        ("anomaly", _) => tr!("Busta di anomalia PEC: il messaggio non arriva da una casella certificata."),
        (_, "accettazione") => tr!("Ricevuta PEC: il gestore ha accettato il messaggio."),
        (_, "avvenuta-consegna") => tr!("Ricevuta PEC: il messaggio è stato consegnato."),
        (_, "presa-in-carico") => tr!("Ricevuta PEC: il gestore del destinatario ha preso in carico il messaggio."),
        (_, "non-accettazione") => tr!("Ricevuta PEC: il gestore non ha accettato il messaggio."),
        (_, "preavviso-errore-consegna") => tr!("Ricevuta PEC: il messaggio non risulta ancora consegnato."),
        (_, "rilevazione-virus") => tr!("Ricevuta PEC: il messaggio è stato fermato per un virus."),
        _ => tr!("Ricevuta PEC: il messaggio non è stato consegnato."),
    }
}
/// Where the attachment `n` is: the file of the message around, and the way into it. `None`: there's no such attachment.
pub fn place(d: &Value, n: usize) -> Option<(Value, String)> {
    let x = attachments(d).get(n)?;
    let index = x["index"].as_u64().unwrap_or(n as u64);
    if d["_root"].is_object() { return Some((d["_root"].clone(), [s(d, "_inside"), &index.to_string()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("."))) }
    Some((match x["part"].as_str() { Some(p) => json!({"part": p}), None => json!({"index": index}) }, String::new()))
}
pub fn query(mail_ref: &MailRef, (root, inside): &(Value, String)) -> String {
    let file = match root["part"].as_str() { Some(p) => format!("part={}", crate::api::q(p)), None => format!("index={}", root["index"]) };
    format!("{}&{file}{}", state::asked_for(mail_ref), if inside.is_empty() { String::new() } else { format!("&inside={inside}") })
}

pub fn open(a: &Rc<App>, n: usize) { let spot = a.read.borrow().as_ref().and_then(|d| place(d, n)); if let Some(p) = spot { fetch(a, p, false) } }
/// Its pictures only when asked: about who sent it we know nothing.
fn fetch(a: &Rc<App>, spot: (Value, String), images: bool) {
    let Some(mail_ref) = a.current() else { return };
    // Of the envelope there may be a copy here.
    let kept = (!images && a.read.borrow().as_ref().is_some_and(|d| !d["_root"].is_object() && original(d).and_then(|n| place(d, n)).as_ref() == Some(&spot))).then(|| (a.copy.clone(), mail_ref.clone()));
    let (api, u) = (a.api.clone(), format!("api/eml?{}{}", query(&mail_ref, &spot), if images { "&remote=1" } else { "" }));
    a.of(&tr!("Un momento…"));
    a.run(async move { match kept { Some((c, r)) => c.envelope(&r, api.load(&u)).await, None => api.load(&u).await } }, move |a, r| {
        if a.current() != Some(mail_ref) { return }
        a.f.set_notice_open(false);
        match r {
            Err(e) => a.mistake(&e),
            Ok(mut v) => {
                (v["_root"], v["_inside"]) = (spot.0, spot.1.into());
                let before = a.read.replace(Some(v));
                if !images { a.outer.borrow_mut().extend(before) }
                turned(a);
            }
        }
    });
}
fn turned(a: &Rc<App>) { *a.invoice.borrow_mut() = None; a.invites.borrow_mut().clear(); a.draw_reading(); a.check(false); crate::invites::load(a) }
/// Back to the message around it.
pub fn leave(a: &Rc<App>) { let Some(d) = a.outer.borrow_mut().pop() else { return }; *a.read.borrow_mut() = Some(d); turned(a) }
pub fn images(a: &Rc<App>) { let spot = a.read.borrow().as_ref().map(|d| (d["_root"].clone(), s(d, "_inside").to_string())); if let Some(p) = spot { fetch(a, p, true) } }

/// What there is to say about the envelope, or about being inside a message.
pub fn notes(a: &App, d: &Value) -> Vec<Note> {
    let c = a.f.global::<C>();
    let inner = d["_root"].is_object();
    let outer = a.outer.borrow();
    // The original of an envelope says what the envelope says.
    let pec = if inner { outer.last().filter(|o| outer.len() == 1 && original(o).and_then(|n| place(o, n)).is_some_and(|p| p.0 == d["_root"] && p.1 == s(d, "_inside"))).map(|o| &o["pec"]) } else { Some(&d["pec"]).filter(|p| p.is_object()) };
    let mut l = vec![];
    if let Some(p) = pec {
        let bad = p["kind"] == "anomaly" || p["kind"] == "receipt" && !matches!(s(p, "receipt"), "accettazione" | "avvenuta-consegna" | "presa-in-carico");
        let action = if inner { tr!("Mostra la busta") } else if original(d).is_some() { tr!("Nascondi la busta") } else { String::new() };
        l.push(Note { id: "busta".into(), glyph: if bad { "i_warning" } else { "i_shield_empty" }.into(), caption: format!("{} {}", pec_label(p), tr!("La firma del gestore non è verificata.")), tint: if bad { c.get_notification() } else { c.get_accent() }, action, other: String::new() });
    } else if inner { l.push(Note { id: "busta".into(), glyph: "i_back".into(), caption: if d["invoice"] == true { tr!("Fattura") } else { tr!("Messaggio allegato") }, tint: c.get_accent(), action: tr!("Torna al messaggio"), other: String::new() }) }
    if inner && d["invoice"] == true { l.push(Note { id: "conti".into(), glyph: "i_receipt".into(), caption: tr!("Mostrata com'è scritta nel file: conti, mittente e IBAN non sono verificati."), tint: c.get_muted(), ..Default::default() }) }
    l
}
/// The envelope's button: in, or out.
pub fn envelope(a: &Rc<App>) {
    if !a.outer.borrow().is_empty() { return leave(a) }
    let n = a.read.borrow().as_ref().and_then(original);
    if let Some(n) = n { open(a, n) }
}
/// Who wrote it, as in the header of a message.
pub fn person(d: &Value) -> header::Person {
    let people = |k: &str| serde_json::from_value::<Vec<Person>>(d[k].clone()).unwrap_or_default();
    if d["invoice"] == true { return header::Person { who: tr!("Fattura"), initials: "€".into(), tint: themes::tint_of("fattura"), ..Default::default() } }
    let who = people("from").into_iter().next().unwrap_or_default();
    let to = people("to").iter().map(|p| p.view().to_string()).collect::<Vec<_>>().join(", ");
    let name = if who.view().is_empty() { tr!("(mittente sconosciuto)") } else { who.view().to_string() };
    header::Person { initials: themes::initials(&name), who: name, to: tr!("a {0}", if to.is_empty() { tr!("(nascosti)") } else { to }), date: d["date"].as_str().and_then(dates::instant).map(|t| dates::short(t, chrono::Local::now())).unwrap_or_default(), tint: themes::tint_of(&who.address), ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_way_in() {
        let d = json!({"pec": {"kind": "message"}, "attachments": [{"filename": "daticert.xml", "mimeType": "application/xml", "index": 0, "part": "1.2"}, {"filename": "postacert.eml", "mimeType": "message/rfc822", "index": 1, "part": "1.3"}]});
        assert_eq!((original(&d), place(&d, 1), place(&d, 2)), (Some(1), Some((json!({"part": "1.3"}), String::new())), None));
        let i = json!({"_root": {"part": "1.3"}, "_inside": "", "attachments": [{"index": 4, "filename": "a.eml"}]});
        assert_eq!(place(&i, 0), Some((json!({"part": "1.3"}), "4".into())));
        let i = json!({"_root": {"index": 0}, "_inside": "4", "attachments": [{"index": 2}]});
        let m = MailRef { account_id: "c".into(), folder: "INBOX".into(), uid: 7, uid_validity: "1".into() };
        assert!(query(&m, &place(&i, 0).unwrap()).ends_with("&index=0&inside=4.2"));
        assert!(original(&json!({"pec": {"kind": "receipt", "receipt": "accettazione"}, "attachments": [{"filename": "postacert.eml"}]})).is_none() && original(&json!({"attachments": [{"filename": "a.eml"}]})).is_none());
        assert!(pec_label(&json!({"kind": "receipt", "receipt": "boh"})).contains("non è stato consegnato") && person(&json!({"from": [], "to": []})).who == "(mittente sconosciuto)");
    }
}

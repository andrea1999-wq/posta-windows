//! The automatic answer while away, in the section "Risposte" of the settings: the server sends it, with Posta closed too. As AwayForm.tsx on the site.
use crate::{app::App, events, replies::redraw, sheet::{self, Card, c_e, datum, list, put, remove, s, v, write_down}};
use serde_json::{Value, json};

const TYPED: [&str; 6] = ["assenza accesa", "assenza dal", "assenza al", "assenza oggetto", "assenza testo", "assenza caselle"];
fn day_of(x: &Value, k: &str) -> String { chrono::NaiveDate::parse_from_str(s(x, k), "%Y-%m-%d").map(events::written).unwrap_or_default() }
/// Typed by hand: empty is no limit.
fn typed_day(k: &str) -> Result<Value, String> {
    use chrono::Datelike;
    let t = v(k);
    if t.trim().is_empty() { return Ok(Value::Null) }
    events::read_day(&t, events::today().year()).map(|d| d.to_string().into()).ok_or_else(|| tr!("Questo giorno non va: {0}", t))
}
/// When it holds, in a few words.
fn period(x: &Value) -> String {
    match (day_of(x, "from"), day_of(x, "until")) {
        (a, b) if a.is_empty() && b.is_empty() => tr!("finché non la spegni"),
        (a, b) if a.is_empty() => tr!("fino al {0}", b),
        (a, b) if b.is_empty() => tr!("dal {0}", a),
        (a, b) => tr!("dal {0} al {1}", a, b),
    }
}
pub fn draw(a: &App, c: &mut Card) {
    c.tab(); c.heading(tr!("Quando sei via"));
    c.error(v("errore assenza"));
    let Some(d) = datum("assenza") else { return };
    let boxes: Vec<(String, String)> = a.p.borrow().mailboxes.iter().map(|b| (b.id.clone(), b.view().to_string())).collect();
    let name = |id: &str| boxes.iter().find(|b| b.0 == id).map(|b| b.1.clone()).unwrap_or_default();
    let active = list(&d["active"]);
    let who: Vec<String> = active.iter().map(|x| name(s(x, "accountId"))).filter(|n| !n.is_empty()).collect();
    if !who.is_empty() { c.caption(tr!("Oggi rispondono da sole: {0}", who.join(", "))); }
    for x in list(&d["office"]) { if active.iter().any(|y| y["office"] == true && y["accountId"] == x["accountId"]) { c.caption(tr!("Per {0} l’ha accesa chi gestisce il server ({1}). Se accendi la tua, vale la tua.", name(s(&x, "accountId")), period(&x["away"]))); } }
    let own = &d["own"];
    let on = if c_e("assenza accesa") { v("assenza accesa") == "1" } else { own["on"] == true };
    c.yes(tr!("Rispondi in automatico"), "", on, |a, yes| { write_down("assenza accesa", if yes { "1" } else { "0" }); redraw(a) });
    c.field("assenza dal", tr!("Primo giorno"), "24/12/2026", &day_of(own, "from")).field("assenza al", tr!("Ultimo giorno"), "6/1/2027", &day_of(own, "until"));
    c.field("assenza oggetto", tr!("Oggetto"), tr!("Vuoto: “Risposta automatica” e l’oggetto del messaggio"), s(own, "subject")).area("assenza testo", tr!("Testo"), s(own, "text"));
    let chosen = chosen(own);
    if boxes.len() > 1 {
        c.yes(tr!("Tutte le caselle"), "", chosen.is_empty(), { let all: Vec<String> = boxes.iter().map(|b| b.0.clone()).collect(); move |a, yes| { write_down("assenza caselle", if yes { String::new() } else { all.join("\n") }); redraw(a) } });
        if !chosen.is_empty() { for (id, n) in &boxes { let (id, l) = (id.clone(), chosen.clone()); c.yes(n, "", l.contains(&id), move |a, yes| { let l: Vec<&str> = l.iter().map(String::as_str).filter(|x| *x != id).chain(yes.then_some(id.as_str())).collect(); write_down("assenza caselle", l.join("\n")); redraw(a) }); } }
    }
    c.icon_button("tasto", "", tr!("Salva"), move |a| {
        let (from, until) = match (typed_day("assenza dal"), typed_day("assenza al")) { (Ok(x), Ok(y)) => (x, y), (Err(e), _) | (_, Err(e)) => return a.of(&e) };
        let body = json!({"on": on, "from": from, "until": until, "subject": v("assenza oggetto").trim(), "text": v("assenza testo"), "accounts": chosen});
        sheet::submit(a, "PUT", "api/away".into(), body, redraw, |a, x| { for k in TYPED { remove(k) } put("assenza", x); a.folders(); a.of(&tr!("Salvata§risposta")) })
    });
    c.caption(tr!("Risponde una volta sola a ogni persona, anche con Posta chiusa. Mai a newsletter, liste, programmi e a chi ti scrive in copia nascosta."));
}
/// None: all of them.
fn chosen(own: &Value) -> Vec<String> { if c_e("assenza caselle") { v("assenza caselle").lines().map(Into::into).collect() } else { list(&own["accounts"]).iter().filter_map(|x| x.as_str().map(Into::into)).collect() } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn when_it_holds() {
        let p = |from: Value, until: Value| period(&json!({"from": from, "until": until}));
        assert_eq!(p(Value::Null, Value::Null), "finché non la spegni");
        assert_eq!((p("2026-12-24".into(), "2027-01-06".into()), p(Value::Null, "2027-01-06".into())), ("dal 24/12/2026 al 06/01/2027".into(), "fino al 06/01/2027".into()));
    }
    #[test]
    fn days_by_hand() {
        write_down("prova dal", "24.12.26"); assert_eq!(typed_day("prova dal"), Ok("2026-12-24".into()));
        write_down("prova dal", " "); assert_eq!(typed_day("prova dal"), Ok(Value::Null));
        write_down("prova dal", "domani"); assert!(typed_day("prova dal").is_err());
    }
    #[test]
    fn which_mailboxes() { assert_eq!((chosen(&json!({"accounts": ["a", "b"]})), chosen(&json!({"accounts": []}))), (vec!["a".to_string(), "b".into()], vec![])) }
}

//! Italian certified mail (PEC): the real message is inside the envelope of the provider, as an attachment. As web/src/reading/pec.ts.
use crate::{
    api::{Api, Outcome},
    conversations::MailRef,
    sheet::{list, text_of},
    state::asked_for,
};
use serde_json::Value;

const GOOD: [&str; 3] = ["accettazione", "avvenuta-consegna", "presa-in-carico"];
/// What changes between the envelope and the message inside.
const CONTENTS: [&str; 7] =
    ["text", "html", "css", "htmlStyle", "remoteContentBlocked", "remoteContentLoaded", "attachments"];

/// The real message, to show in place of the envelope. A receipt is read as it is.
fn original(d: &Value) -> Option<Value> {
    if !d["pec"].is_object() || d["pec"]["kind"] == "receipt" {
        return None;
    }
    list(&d["attachments"]).into_iter().find(|a| text_of(a, "filename").eq_ignore_ascii_case("postacert.eml"))
}
/// An anomaly, or a receipt that says it didn't arrive.
pub fn trouble(p: &Value) -> bool {
    p["kind"] == "anomaly" || p["kind"] == "receipt" && !GOOD.contains(&text_of(p, "receipt"))
}
/// What the envelope declares. Never "certified" said by us: the signature isn't verified, and anyone can write those headers.
pub fn label(p: &Value) -> String {
    let t = match (text_of(p, "kind"), text_of(p, "receipt")) {
        ("message", _) => tr!("Posta certificata (PEC): questo è il messaggio originale, dentro la busta del gestore."),
        ("anomaly", _) => tr!("Busta di anomalia PEC: il messaggio non arriva da una casella certificata."),
        (_, "accettazione") => tr!("Ricevuta PEC: il gestore ha accettato il messaggio."),
        (_, "avvenuta-consegna") => tr!("Ricevuta PEC: il messaggio è stato consegnato."),
        (_, "presa-in-carico") => tr!("Ricevuta PEC: il gestore del destinatario ha preso in carico il messaggio."),
        (_, "non-accettazione") => tr!("Ricevuta PEC: il gestore non ha accettato il messaggio."),
        (_, "preavviso-errore-consegna") => tr!("Ricevuta PEC: il messaggio non risulta ancora consegnato."),
        (_, "rilevazione-virus") => tr!("Ricevuta PEC: il messaggio è stato fermato per un virus."),
        _ => tr!("Ricevuta PEC: il messaggio non è stato consegnato."),
    };
    format!("{t} {}", tr!("La firma del gestore non è verificata."))
}
/// Reads the message inside, if there is one, and puts it in view. Without it, the envelope is still there to read.
pub async fn open(api: &Api, r: &MailRef, d: &mut Value, pictures: bool) -> Outcome<()> {
    let Some(a) = original(d) else { return Ok(()) };
    let which = match a["part"].as_str() {
        Some(p) => format!("part={}", crate::api::escape(p)),
        None => format!("index={}", a["index"].as_i64().unwrap_or(0)),
    };
    let v = api
        .load(&format!("api/attachment/message?{}&{which}{}", asked_for(r), if pictures { "&remote=1" } else { "" }))
        .await?;
    put(d, &a, v);
    Ok(())
}
/// `a`: the attachment the message `v` was in. Its own attachments are reached through it.
fn put(d: &mut Value, a: &Value, mut v: Value) {
    if let Some(l) = v["attachments"].as_array_mut() {
        for x in l {
            x["inside"] = x["index"].take();
            for k in ["part", "index"] {
                x[k] = a[k].clone()
            }
        }
    }
    d["other"] = CONTENTS.iter().map(|k| (k.to_string(), v[*k].take())).collect::<serde_json::Map<_, _>>().into();
    swap_envelope(d);
}
/// The message as it arrived, whichever of the two is in view.
pub fn envelope(mut d: Value) -> Value {
    if d["inside"] == true {
        swap_envelope(&mut d)
    }
    d
}
/// From the message to its envelope, and back.
pub fn swap_envelope(d: &mut Value) {
    let mut o = d["other"].take();
    for k in CONTENTS {
        let x = o[k].take();
        o[k] = d[k].take();
        d[k] = x
    }
    d["other"] = o;
    d["inside"] = (d["inside"] != true).into();
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn envelope_and_message() {
        let mut d = json!({
            "pec": {"kind": "message", "receipt": ""},
            "text": "busta",
            "html": null,
            "subject": "POSTA CERTIFICATA",
            "attachments": [
                {"filename": "daticert.xml", "index": 0},
                {"filename": "Postacert.eml", "index": 1, "part": "2"},
            ],
        });
        let a = original(&d).unwrap();
        put(
            &mut d,
            &a,
            json!({"text": "vero", "html": "<p>vero</p>", "attachments": [{"filename": "a.pdf", "index": 3}]}),
        );
        assert_eq!(
            (text_of(&d, "text"), d["inside"] == true, &d["attachments"][0]),
            ("vero", true, &json!({"filename": "a.pdf", "inside": 3, "index": 1, "part": "2"}))
        );
        swap_envelope(&mut d);
        assert_eq!(
            (text_of(&d, "text"), d["inside"] == true, list(&d["attachments"]).len(), text_of(&d, "subject")),
            ("busta", false, 2, "POSTA CERTIFICATA")
        );
        swap_envelope(&mut d);
        assert_eq!(text_of(&d, "text"), "vero");
        assert_eq!(
            (text_of(&envelope(d.clone()), "text"), text_of(&envelope(envelope(d.clone())), "text")),
            ("busta", "busta")
        );
    }
    #[test]
    fn receipts() {
        let p = |k: &str, r: &str| json!({"kind": k, "receipt": r});
        assert!(
            original(&json!({"pec": p("receipt", "accettazione"), "attachments": [{"filename": "postacert.eml"}]}))
                .is_none()
                && original(&json!({"attachments": [{"filename": "postacert.eml"}]})).is_none()
        );
        assert!(
            !trouble(&p("receipt", "avvenuta-consegna"))
                && trouble(&p("receipt", "errore-consegna"))
                && trouble(&p("anomaly", ""))
                && !trouble(&p("message", ""))
        );
        assert!(
            label(&p("receipt", "avvenuta-consegna")).contains("consegnato")
                && label(&p("receipt", "boh")).contains("non è stato")
        );
    }
}

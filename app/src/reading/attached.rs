//! A message inside another one: an attached .eml, or the original that comes with a certified mail (PEC) receipt. It's read in the place
//! of the message around it, kept in `around`, which comes back with a click. As the site does under the attachment (AttachmentViewer.tsx).
use crate::{
    app::App,
    conversations::Person,
    dates,
    header::{self, Note},
    sheet::text_of,
    themes,
};
use serde_json::Value;
use std::rc::Rc;

/// As on the server (`is_message`).
pub fn is_eml(a: &Value) -> bool {
    text_of(a, "mimeType") == "message/rfc822" || text_of(a, "filename").to_lowercase().ends_with(".eml")
}
pub fn is_inner(d: &Value) -> bool {
    d["around"].is_object()
}
/// The message that arrived, whichever is in view.
pub fn outermost(d: &Value) -> &Value {
    let mut d = d;
    while is_inner(d) {
        d = &d["around"]
    }
    d
}
/// The way down to an attachment: a number, or more of them with a dot between.
pub fn path_to(a: &Value) -> Option<String> {
    a["inside"].as_i64().map(|n| n.to_string()).or_else(|| a["inside"].as_str().map(String::from))
}
/// `a`: the attachment the message `v` was in. Its own attachments are reached through it.
fn put(around: Value, a: &Value, route: String, mut v: Value) -> Value {
    let before = path_to(a).map(|w| w + ".").unwrap_or_default();
    if let Some(l) = v["attachments"].as_array_mut() {
        for x in l {
            x["inside"] = format!("{before}{}", x["index"].as_i64().unwrap_or(0)).into();
            for k in ["part", "index"] {
                x[k] = a[k].clone()
            }
        }
    }
    v["around"] = around;
    v["via"] = route.into();
    v
}

pub fn open(a: &Rc<App>, n: usize) {
    let (Some((mail_ref, _, route)), Some(before)) = (a.about(n), a.read.borrow().clone()) else { return };
    let (api, u) = (a.api.clone(), format!("api/attachment/message?{route}"));
    a.say(&tr!("Un momento…"));
    a.run(async move { api.load(&u).await }, move |a, r| {
        // Meanwhile another one may have been opened, or the envelope turned.
        if a.current() != Some(mail_ref) || a.read.borrow().as_ref() != Some(&before) {
            return;
        }
        a.f.set_notice_open(false);
        match r {
            Ok(v) => {
                let x = before["attachments"][n].clone();
                a.read_instead(put(before, &x, route, v))
            }
            Err(e) => a.mistake(&e),
        }
    });
}
/// Its pictures only when asked: about who sent it we know nothing.
pub fn images(a: &Rc<App>) {
    let (Some(mail_ref), Some(before)) = (a.current(), a.read.borrow().clone()) else { return };
    let (api, u) = (a.api.clone(), format!("api/attachment/message?{}&remote=1", text_of(&before, "via")));
    a.run(async move { api.load(&u).await }, move |a, r| {
        if a.current() != Some(mail_ref) || a.read.borrow().as_ref() != Some(&before) {
            return;
        }
        match r {
            Ok(mut v) => {
                for k in ["attachments", "around", "via"] {
                    v[k] = before[k].clone()
                }
                a.read_instead(v)
            }
            Err(e) => a.mistake(&e),
        }
    });
}
/// Back to the message around it. False: there is none.
pub fn leave(a: &App) -> bool {
    let around = a.read.borrow_mut().as_mut().filter(|d| is_inner(d)).map(|d| d["around"].take());
    let Some(d) = around else { return false };
    a.read_instead(d);
    true
}

pub fn note(tint: slint::Color) -> Note {
    Note {
        id: "torna".into(),
        glyph: "i_back".into(),
        caption: tr!("Messaggio allegato"),
        tint,
        action: tr!("Torna al messaggio"),
        other: String::new(),
    }
}
/// Its own subject and people in the header, in place of those of the message around.
pub fn header(d: &Value, h: header::Header) -> header::Header {
    if !is_inner(d) {
        return h;
    }
    header::Header {
        subject: Some(text_of(d, "subject"))
            .filter(|x| !x.trim().is_empty())
            .map_or_else(|| tr!("(senza oggetto)"), Into::into),
        which: 0,
        people: vec![person(d)],
        shield: None,
        pixel: None,
        long: false,
        invites: vec![],
        ..h
    }
}
fn person(d: &Value) -> header::Person {
    let people = |k: &str| serde_json::from_value::<Vec<Person>>(d[k].clone()).unwrap_or_default();
    let who = people("from").into_iter().next().unwrap_or_default();
    let to = people("to").iter().map(|p| p.view().to_string()).collect::<Vec<_>>().join(", ");
    let name = if who.view().is_empty() { tr!("(mittente sconosciuto)") } else { who.view().to_string() };
    header::Person {
        initials: themes::initials(&name),
        who: name,
        to: tr!("a {0}", if to.is_empty() { tr!("(nascosti)") } else { to }),
        date: d["date"]
            .as_str()
            .and_then(dates::instant)
            .map(|t| dates::short(t, chrono::Local::now()))
            .unwrap_or_default(),
        tint: themes::tint_of(&who.address),
        ..Default::default()
    }
}
/// What `about` adds to the address of an attachment.
pub fn inside(x: &Value) -> String {
    path_to(x).map(|w| format!("&inside={w}")).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn the_way_in_and_out() {
        // A receipt has the original with it: it isn't put in view by itself, and a click opens it.
        let d = json!({
            "subject": "CONSEGNA",
            "pec": {"kind": "receipt", "receipt": "avvenuta-consegna"},
            "attachments": [
                {"filename": "daticert.xml", "mimeType": "application/xml", "index": 0},
                {"filename": "postacert.eml", "mimeType": "application/octet-stream", "index": 1, "part": "2"},
            ],
        });
        assert!(
            !is_eml(&d["attachments"][0])
                && is_eml(&d["attachments"][1])
                && is_eml(&json!({"filename": "x", "mimeType": "message/rfc822"}))
        );
        let one = put(
            d.clone(),
            &d["attachments"][1],
            "v".into(),
            json!({
                "subject": "Convocazione",
                "from": [],
                "to": [],
                "attachments": [{"filename": "a.eml", "index": 4}],
            }),
        );
        assert_eq!(
            (inside(&one["attachments"][0]).as_str(), &one["attachments"][0]["part"], &one["attachments"][0]["index"]),
            ("&inside=4", &json!("2"), &json!(1))
        );
        let two = put(
            one.clone(),
            &one["attachments"][0],
            "v".into(),
            json!({"attachments": [{"filename": "b.pdf", "index": 2}]}),
        );
        assert_eq!(
            (inside(&two["attachments"][0]).as_str(), text_of(outermost(&two), "subject"), is_inner(&d)),
            ("&inside=4.2", "CONSEGNA", false)
        );
        assert_eq!((inside(&json!({"inside": 3})).as_str(), inside(&json!({"index": 3})).as_str()), ("&inside=3", ""));
        let h = header(&one, Default::default());
        assert_eq!((h.subject.as_str(), h.people.len()), ("Convocazione", 1));
        assert_eq!(header(&d, header::Header { subject: "fuori".into(), ..Default::default() }).subject, "fuori");
    }
}

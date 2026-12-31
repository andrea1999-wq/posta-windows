//! Which signature goes under a message, as web/src/signatures/choose.ts. The list is kept while the program is open.
use crate::{
    app::App,
    sheet::{list, text_of},
};
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};

thread_local!(static ALL: RefCell<Option<Vec<Value>>> = const { RefCell::new(None) });

pub fn all() -> Vec<Value> {
    ALL.with_borrow(|l| l.clone().unwrap_or_default())
}
pub fn keep(l: Option<Vec<Value>>) {
    ALL.set(l)
}
/// Put in the list what the server has just saved, or take it away (`x` null).
pub fn put(id: &str, x: Value) {
    ALL.with_borrow_mut(|l| {
        let l = l.get_or_insert_default();
        match (l.iter().position(|y| text_of(y, "id") == id), x.is_null()) {
            (Some(n), false) => l[n] = x,
            (Some(n), true) => {
                l.remove(n);
            }
            (None, false) => l.push(x),
            _ => {}
        }
    });
}
/// A server that has them. An older one has a plain text for each mailbox.
pub fn supported(a: &App) -> bool {
    a.p.borrow().io["preferences"].get("signatureUse").is_some()
}
/// The signatures for everybody, put in by the server while a message leaves.
pub fn office_known(a: &App) -> bool {
    crate::state::has(a.p.borrow().io["version"].as_str().unwrap_or(""), (1, 29), (99, 0))
}
/// What will be added to a message of this mailbox, said to whoever writes; empty if nothing.
pub fn office(v: &Value) -> String {
    let names =
        |k: &str| v[k].as_array().map(|l| l.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>()).unwrap_or_default();
    let (instead, below) = (names("instead"), names("below"));
    let all = instead.iter().take(1).chain(&below).copied().collect::<Vec<_>>().join(", ");
    if !instead.is_empty() {
        tr!("Alla partenza la tua firma lascia il posto a quella decisa da chi gestisce: {0}", all)
    } else if !below.is_empty() {
        tr!("Alla partenza sotto la tua firma si aggiunge: {0}", all)
    } else {
        String::new()
    }
}
/// Reads them again. The first time the server gives a name to those written before, and notes where each one goes.
pub fn load(a: &Rc<App>, then: impl FnOnce(&Rc<App>, bool) + Send + 'static) {
    if !supported(a) {
        return then(a, false);
    }
    let (api, first) = (a.api.clone(), a.p.borrow().preference("signatureUse").is_null());
    a.run(
        async move {
            let l = api.load("api/signatures").await?;
            Ok((l, if first { Some(api.load("api/me").await?) } else { None }))
        },
        |a, r| {
            let yes = match r {
                Ok((l, me)) => {
                    keep(Some(list(&l)));
                    if let Some(me) = me {
                        a.p.borrow_mut().io = me
                    }
                    true
                }
                Err(_) => false,
            };
            then(a, yes)
        },
    );
}
pub fn using(a: &App) -> Value {
    let u = a.p.borrow().preference("signatureUse").clone();
    if u.is_object() { u } else { json!({"line": true, "photo": 800, "boxes": {}}) }
}

/// Those a mailbox can use: its own, and those for all. Without a mailbox only those for all.
pub fn usable(all: &[Value], account: &str) -> Vec<Value> {
    all.iter()
        .filter(|x| x["template"] != true && (x["accountId"].is_null() || x["accountId"] == account))
        .cloned()
        .collect()
}
/// The one that goes by itself. One since deleted, or moved to another mailbox, counts as not chosen.
pub fn chosen(all: &[Value], using: &Value, account: &str, reply: bool) -> Option<Value> {
    let mine = usable(all, account);
    let steps = [(account, "reply"), ("", "reply"), (account, "fresh"), ("", "fresh")];
    for (mailbox, kind) in &steps[if reply { 0 } else { 2 }..] {
        match using["boxes"][*mailbox][*kind].as_str() {
            Some("") => return None,
            Some(id) => {
                if let Some(x) = mine.iter().find(|x| x["id"] == id) {
                    return Some(x.clone());
                }
            }
            None => {}
        }
    }
    None
}
/// What goes under the text. Without a signature its place stays, so that one can be put there later.
pub fn block(x: Option<&Value>, line: bool) -> String {
    format!(
        "<div class=\"posta-firma\">{}</div>",
        x.map(|x| format!("{}{}", if line { "<div>-- </div>" } else { "" }, text_of(x, "html"))).unwrap_or_default()
    )
}
/// What the signature says, on one line.
pub fn plain_text(x: &Value) -> String {
    let mut o = String::new();
    let mut inside = false;
    for c in text_of(x, "html").chars() {
        match c {
            '<' => {
                inside = true;
                if !o.ends_with(' ') {
                    o.push(' ')
                }
            }
            '>' => inside = false,
            c if !inside => o.push(c),
            _ => {}
        }
    }
    let o = o
        .replace("&nbsp;", " ")
        .replace("&middot;", "·")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&amp;", "&");
    o.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(90).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn one(id: &str, account: Value, template: bool) -> Value {
        json!({
            "id": id,
            "name": id,
            "html": format!("<div><b>{id}</b><br>a &amp; b</div>"),
            "accountId": account,
            "template": template,
        })
    }
    #[test]
    fn which_goes() {
        let l = [one("a", Value::Null, false), one("b", json!("1"), false), one("m", Value::Null, true)];
        let id = |u: &Value, account: &str, reply| chosen(&l, u, account, reply).map(|x| text_of(&x, "id").to_string());
        let u = json!({"boxes": {"": {"fresh": "a", "reply": null}, "1": {"fresh": "b", "reply": ""}}});
        assert_eq!(
            (id(&u, "1", false), id(&u, "1", true), id(&u, "2", false), id(&u, "2", true)),
            (Some("b".into()), None, Some("a".into()), Some("a".into()))
        );
        // Of another mailbox, deleted, or a template: not chosen.
        for x in ["b", "gone", "m"] {
            assert_eq!(
                id(
                    &json!({"boxes": {"": {"fresh": "a", "reply": null}, "2": {"fresh": x, "reply": null}}}),
                    "2",
                    false
                ),
                Some("a".into()),
                "{x}"
            )
        }
        assert_eq!((usable(&l, "1").len(), usable(&l, "").len(), id(&json!({"boxes": {}}), "1", true)), (2, 1, None));
    }
    #[test]
    fn under_the_text() {
        let x = one("Ada", Value::Null, false);
        assert_eq!(
            (block(None, true), plain_text(&x)),
            ("<div class=\"posta-firma\"></div>".into(), "Ada a & b".into())
        );
        assert!(
            block(Some(&x), true).starts_with("<div class=\"posta-firma\"><div>-- </div><div><b>Ada")
                && !block(Some(&x), false).contains("--")
        );
    }
}

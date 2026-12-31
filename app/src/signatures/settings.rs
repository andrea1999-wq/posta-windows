//! The section "Firme" of the settings, as SignatureSettings.tsx and WhereUsed.tsx on the site: the signatures, the templates, and which goes where.
use crate::{
    app::{App, entry},
    choose::{all, chosen, keep, load, plain_text, put, supported, usable, using},
    composer,
    settings::{card, show},
    sheet::{self, Card, Entry, set_typed, text_of, typed},
};
use serde_json::{Value, json};
use std::rc::Rc;

/// In a choice, doing as elsewhere.
const SAME: &str = "*";
const PHOTOS: [i64; 4] = [400, 800, 1600, 0];

pub fn open(a: &Rc<App>) {
    draw(a);
    load(a, |a, yes| {
        if sheet::is_open("impostazioni/firme") {
            if !yes {
                set_typed("errore", tr!("Non riesco a leggere le firme."))
            }
            draw(a)
        }
    })
}
fn mailboxes(a: &App) -> Vec<(String, String)> {
    a.p.borrow().mailboxes.iter().map(|c| (c.id.clone(), c.view().to_string())).collect()
}
fn set(a: &Rc<App>, u: Value) {
    a.set_preference("signatureUse", u, draw)
}

fn draw(a: &Rc<App>) {
    let mut c = card(a, "firme");
    c.mistakes();
    c.tab();
    c.heading(tr!("Le tue firme"));
    let l = all();
    for x in l.iter().filter(|x| x["template"] != true) {
        row(a, &mut c, x, &l)
    }
    if usable_nowhere(&l) {
        c.caption(tr!("Nessuna firma"));
    }
    c.icon_button("tasto", "i_plus", tr!("Nuova firma"), |a| add(a, false));
    where_used(a, &mut c, &l);
    c.tab();
    c.heading(tr!("I tuoi modelli"));
    for x in l.iter().filter(|x| x["template"] == true) {
        row(a, &mut c, x, &l)
    }
    c.icon_button("tasto2", "i_plus", tr!("Nuovo modello"), |a| add(a, true));
    c.caption(tr!("Un modello è un punto di partenza: lo trovi, insieme a quelli già pronti, quando modifichi una firma. Anche una firma si può salvare come modello."));
    if a.p.borrow().io["manager"] == true && crate::choose::office_known(a) {
        c.tab();
        c.heading(tr!("Firme per tutti"));
        c.caption(tr!("Le decidi tu per tutta l’azienda, e il server le mette in ogni messaggio che parte."));
        c.icon_button("tasto2", "i_outside", tr!("Apri nel browser"), |a| {
            let to = format!("{}/?settings=firme", a.store.load().addr.trim_end_matches('/'));
            crate::file::outside(&to)
        });
    }
    show(c, a, "firme");
}
fn usable_nowhere(l: &[Value]) -> bool {
    l.iter().all(|x| x["template"] == true)
}
/// "In uso in Lavoro, Casa".
fn used_by(x: &Value, l: &[Value], u: &Value, boxes: &[(String, String)]) -> String {
    let names: Vec<&str> = boxes
        .iter()
        .filter(|b| [false, true].iter().any(|r| chosen(l, u, &b.0, *r).is_some_and(|y| y["id"] == x["id"])))
        .map(|b| b.1.as_str())
        .collect();
    if names.is_empty() {
        tr!("non usata")
    } else if names.len() == boxes.len() && names.len() > 1 {
        tr!("in uso ovunque")
    } else {
        tr!("in uso in {0}", names.join(", "))
    }
}
fn row(a: &App, c: &mut Card, x: &Value, l: &[Value]) {
    let boxes = mailboxes(a);
    let template = x["template"] == true;
    let whose = match x["accountId"].as_str() {
        Some(id) => tr!("Solo per {0}", boxes.iter().find(|b| b.0 == id).map_or("", |b| b.1.as_str())),
        None => tr!("Per tutte le caselle"),
    };
    let hint = if template {
        plain_text(x)
    } else {
        format!("{whose} · {}\n{}", used_by(x, l, &using(a), &boxes), plain_text(x))
    };
    let (x1, x2, x3, x4, x5) = (x.clone(), x.clone(), x.clone(), x.clone(), x.clone());
    let mut e = Entry::of(text_of(x, "name"))
        .glyph(if template { "i_table" } else { "i_signature" })
        .hint(hint.trim())
        .tap(move |a| edit(a, x1.clone()))
        .with("i_write", tr!("Modifica"), move |a| edit(a, x2.clone()));
    e = e.with_menu("i_copy", tr!("Copia"), move |a, p| {
        let x = x3.clone();
        if x["template"] == true {
            return save(a, copy(&x, x["accountId"].clone()));
        }
        pick(a, p, move |a, to| save(a, copy(&x, to)))
    });
    if !template && !boxes.is_empty() {
        e = e.with_menu("i_move", tr!("Sposta"), move |a, p| {
            let mut x = x4.clone();
            pick(a, p, move |a, to| {
                x["accountId"] = to;
                save(a, x)
            })
        })
    }
    c.entry(e.with("i_delete", tr!("Elimina"), move |a| {
        let id = text_of(&x5, "id").to_string();
        a.ask(&tr!("Eliminare “{0}”?", text_of(&x5, "name")), "", &tr!("Elimina"), true, move |a| {
            sheet::submit(
                a,
                "DELETE",
                format!("api/signatures/{}", crate::api::escape(&id)),
                Value::Null,
                draw,
                move |_, _| put(&id, Value::Null),
            )
        });
    }));
}
/// Without its id it's a new one; in the same place its name says so.
fn copy(x: &Value, to: Value) -> Value {
    let mut y = x.clone();
    if y["accountId"] == to {
        y["name"] = tr!("{0} (copia)", text_of(x, "name")).chars().take(60).collect::<String>().into()
    }
    y["accountId"] = to;
    y["id"] = Value::Null;
    y
}
fn pick(a: &Rc<App>, (x, y): (f32, f32), f: impl FnOnce(&Rc<App>, Value) + 'static) {
    let mut l = vec![entry("*", "i_mailboxes", tr!("Tutte le caselle"))];
    l.extend(mailboxes(a).into_iter().map(|(id, n)| entry(&id, "i_inbox", n)));
    a.open_menu(x, y, l, move |a, id| f(a, if id == "*" { Value::Null } else { id.into() }));
}
fn save(a: &Rc<App>, x: Value) {
    let (m, route) = match x["id"].as_str() {
        Some(id) => ("PUT", format!("api/signatures/{}", crate::api::escape(id))),
        None => ("POST", "api/signatures".into()),
    };
    sheet::submit(a, m, route, x, draw, |_, v| put(&text_of(&v, "id").to_string(), v.clone()));
}
fn add(a: &Rc<App>, template: bool) {
    let x = json!({
        "name": if template { tr!("Nuovo modello") } else { tr!("Nuova firma") },
        "html": "<div><br></div>",
        "accountId": null,
        "template": template,
        "design": null,
    });
    sheet::submit(a, "POST", "api/signatures".into(), x, draw, move |a, v| {
        put(&text_of(&v, "id").to_string(), v.clone());
        let mut u = using(a);
        // The first one is meant to be used.
        if template || chosen(&all(), &u, "", false).is_some() {
            return edit(a, v);
        }
        let mut b = u["boxes"][""].clone();
        if !b.is_object() {
            b = json!({"reply": null})
        }
        b["fresh"] = v["id"].clone();
        u["boxes"][""] = b;
        a.set_preference("signatureUse", u, move |a| edit(a, v));
    });
}
fn edit(a: &Rc<App>, x: Value) {
    sheet::close(a);
    composer::sign(a, x)
}

fn where_used(a: &Rc<App>, c: &mut Card, l: &[Value]) {
    let (u, boxes, mailbox) = (using(a), mailboxes(a), typed("firme di"));
    c.tab();
    c.heading(tr!("Quale usare"));
    if boxes.len() > 1 {
        let differs = |id: &str| ["fresh", "reply"].iter().any(|k| u["boxes"][id][*k].is_string());
        let entries =
            std::iter::once((String::new(), tr!("Tutte le caselle")))
                .chain(boxes.iter().map(|(id, n)| {
                    (id.clone(), if differs(id) { format!("{n} {}", tr!("(diversa)")) } else { n.clone() })
                }))
                .collect();
        c.chosen(tr!("Casella"), entries, &mailbox, |a, k| {
            set_typed("firme di", k);
            draw(a)
        });
    }
    let mine = usable(l, &mailbox);
    for (kind, heading) in [("fresh", tr!("Messaggi nuovi")), ("reply", tr!("Risposte e inoltri"))] {
        let same = if !mailbox.is_empty() {
            Some(tr!("Come per tutte le caselle"))
        } else if kind == "reply" {
            Some(tr!("Come nei messaggi nuovi"))
        } else {
            None
        };
        let id = &u["boxes"][mailbox.as_str()][kind];
        let now = match id.as_str() {
            Some(id) if id.is_empty() || mine.iter().any(|x| x["id"] == id) => id.to_string(),
            _ if same.is_some() => SAME.into(),
            _ => String::new(),
        };
        let mut entries: Vec<(String, String)> = same.into_iter().map(|t| (SAME.into(), t)).collect();
        entries.push((String::new(), tr!("Nessuna firma")));
        entries.extend(mine.iter().map(|x| (text_of(x, "id").into(), text_of(x, "name").into())));
        let (u, mailbox) = (u.clone(), mailbox.clone());
        c.chosen(heading, entries, &now, move |a, id| {
            let mut u = u.clone();
            let b = &mut u["boxes"][mailbox.as_str()];
            if !b.is_object() {
                *b = json!({"fresh": null, "reply": null})
            }
            b[kind] = if id == SAME { Value::Null } else { id.into() };
            set(a, u)
        });
    }
    c.caption(tr!("Mentre scrivi puoi sempre sceglierne un’altra, con il pulsante della firma in basso."));
    {
        let u = u.clone();
        c.switch(tr!("Riga “--” sopra la firma"), "", u["line"] == true, move |a, yes| {
            let mut u = u.clone();
            u["line"] = yes.into();
            set(a, u)
        });
    }
    let now = u["photo"].as_i64().unwrap_or(800);
    let mut widths = PHOTOS.to_vec();
    if !widths.contains(&now) {
        widths.push(now)
    }
    c.chosen(
        tr!("Foto nelle firme"),
        widths
            .into_iter()
            .map(|n| (n.to_string(), if n == 0 { tr!("Come sono") } else { tr!("Larghe al massimo {0} pixel", n) }))
            .collect(),
        &now.to_string(),
        move |a, n| {
            let mut u = u.clone();
            u["photo"] = n.parse::<i64>().unwrap_or(800).into();
            set(a, u)
        },
    );
    c.caption(tr!("Una firma parte con ogni messaggio: foto più piccole, messaggi più leggeri. Vale per quelle che aggiungi da ora."));
}
/// Signed out.
pub fn empty_out() {
    keep(None)
}
/// Read ahead, so that they are there when one starts writing.
pub fn ahead(a: &Rc<App>) {
    if supported(a) {
        load(a, |_, _| {})
    }
}
/// For the walk through the screens: opens the nth one.
#[cfg(debug_assertions)]
pub fn try_out(a: &Rc<App>, arg: &str) {
    if let Some(x) = all().into_iter().nth(arg.parse().unwrap_or(0)) {
        edit(a, x)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn copies() {
        let x = json!({"id": "1", "name": "Lavoro", "accountId": null});
        let (y, z) = (copy(&x, Value::Null), copy(&x, "2".into()));
        assert_eq!(
            (text_of(&y, "name"), &y["id"], text_of(&z, "name"), &z["accountId"]),
            ("Lavoro (copia)", &Value::Null, "Lavoro", &json!("2"))
        );
    }
    #[test]
    fn where_it_is_used() {
        let l = [json!({"id": "a", "accountId": null}), json!({"id": "b", "accountId": null})];
        let boxes = [("1".to_string(), "Casa".to_string()), ("2".into(), "Lavoro".into())];
        let u = json!({"boxes": {"": {"fresh": "a", "reply": null}, "2": {"fresh": null, "reply": "b"}}});
        assert_eq!(
            (used_by(&l[0], &l, &u, &boxes), used_by(&l[1], &l, &u, &boxes)),
            ("in uso ovunque".into(), "in uso in Lavoro".into())
        );
        assert_eq!(used_by(&json!({"id": "c"}), &l, &u, &boxes), "non usata");
    }
}

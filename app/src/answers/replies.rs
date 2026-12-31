//! The section "Risposte" of the settings, as ReplySettings.tsx on the site: ready-made replies, and the automatic one. Those with a look of their own, and those for everybody, are changed on the site.
use crate::{
    app::App,
    away,
    settings::{card, show},
    sheet::{self, Card, Entry, clear, fetched, list, set_typed, text_of, typed},
};
use serde_json::{Value, json};
use std::rc::Rc;

/// Which one is being written: its id, "new" for another one, "" for none.
const OPEN: &str = "risposta aperta";
pub fn open(a: &Rc<App>) {
    draw(a);
    sheet::ask(a, "api/replies", "risposte", draw);
    sheet::ask(a, "api/away", "assenza", draw)
}
pub fn on_the_site(a: &App) {
    crate::file::outside(&format!("{}/?settings=risposte", a.store.load().addr.trim_end_matches('/')))
}

/// The text of a reply without a look of its own, to be written here too. None: it has one, which would be lost.
fn plain(html: &str) -> Option<String> {
    let (mut o, mut rest) = (String::new(), html);
    let mut empty = false;
    while let Some(n) = rest.find('<') {
        o += &rest[..n];
        let end = n + rest[n..].find('>')?;
        let bare = empty && n == 0;
        empty = false;
        match rest[n + 1..end].trim_end_matches('/').trim() {
            "div" | "p" => empty = true,
            // The one that holds an empty line open says nothing more.
            "br" => {
                if !bare {
                    o.push('\n')
                }
            }
            "/div" | "/p" => o.push('\n'),
            _ => return None,
        }
        rest = &rest[end + 1..];
    }
    o += rest;
    Some(
        o.replace("&nbsp;", " ")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&#39;", "'")
            .replace("&amp;", "&")
            .trim_end()
            .to_string(),
    )
}
fn html_of(t: &str) -> String {
    t.trim_end()
        .lines()
        .map(|l| {
            if l.trim().is_empty() {
                "<div><br></div>".into()
            } else {
                format!("<div>{}</div>", crate::document::caption(l))
            }
        })
        .collect()
}
/// The first words, to tell one from another.
fn begins(html: &str) -> String {
    let (mut o, mut inside) = (String::new(), false);
    for c in html.chars() {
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
    let t = plain(&o.split_whitespace().collect::<Vec<_>>().join(" ")).unwrap_or_default();
    if t.chars().count() > 90 { format!("{}…", t.chars().take(90).collect::<String>().trim_end()) } else { t }
}
/// What fills itself in, as it's written in the text.
fn fields() -> String {
    [tr!("destinatario§campo"), tr!("oggetto§campo"), tr!("oggi§campo"), tr!("nome")]
        .iter()
        .map(|x| format!("{{{{{x}}}}}"))
        .collect::<Vec<_>>()
        .join("  ")
}

fn draw(a: &Rc<App>) {
    let mut c = card(a, "risposte");
    c.mistakes();
    c.error(typed("errore risposte"));
    c.tab();
    c.heading(tr!("Risposte pronte"));
    c.caption(tr!("Testi che scrivi spesso: si mettono nel messaggio con un tocco, con il nome del destinatario e i tuoi dati già al loro posto."));
    let d = fetched("risposte").unwrap_or_default();
    for x in list(&d["own"]) {
        if typed(OPEN) == text_of(&x, "id") {
            form(&mut c, text_of(&x, "id").into(), text_of(&x, "name"), &plain(text_of(&x, "html")).unwrap_or_default())
        } else {
            row(&mut c, x)
        }
    }
    for x in list(&d["shared"]) {
        c.entry(
            Entry::of(text_of(&x, "name"))
                .glyph("i_people")
                .hint(begins(text_of(&x, "html")))
                .value(tr!("condivisa§risposta")),
        );
    }
    if typed(OPEN) == "new" {
        form(&mut c, String::new(), "", "")
    } else {
        c.icon_button("tasto", "i_plus", tr!("Nuova risposta pronta"), |a| write(a, "new"));
    }
    away::draw(a, &mut c);
    if a.p.borrow().io["manager"] == true {
        c.tab();
        c.heading(tr!("Per tutti"));
        c.caption(tr!("Le risposte pronte condivise, e la risposta automatica di chi è via e non l’ha accesa."));
        c.icon_button("tasto2", "i_outside", tr!("Apri nel browser"), |a| on_the_site(a));
    }
    show(c, a, "risposte");
}
pub fn redraw(a: &Rc<App>) {
    if sheet::is_open("impostazioni/risposte") {
        draw(a)
    }
}
fn write(a: &Rc<App>, which: &str) {
    for k in ["nome risposta", "testo risposta"] {
        clear(k)
    }
    set_typed(OPEN, which);
    draw(a)
}
fn row(c: &mut Card, x: Value) {
    let (id, name, simple) =
        (text_of(&x, "id").to_string(), text_of(&x, "name").to_string(), plain(text_of(&x, "html")).is_some());
    let id2 = id.clone();
    let edit = move |a: &Rc<App>| if simple { write(a, &id2) } else { on_the_site(a) };
    let edit2 = edit.clone();
    c.entry(
        Entry::of(&name)
            .glyph("i_ready")
            .hint(begins(text_of(&x, "html")))
            .tap(edit)
            .with("i_write", tr!("Modifica"), edit2)
            .with("i_delete", tr!("Elimina"), move |a| {
                let id = id.clone();
                a.ask(&tr!("Eliminare “{0}”?", name), "", &tr!("Elimina"), true, move |a| {
                    sheet::submit(
                        a,
                        "DELETE",
                        format!("api/replies/{}", crate::api::escape(&id)),
                        Value::Null,
                        draw,
                        |a, _| sheet::ask(a, "api/replies", "risposte", draw),
                    )
                })
            }),
    );
}
fn form(c: &mut Card, id: String, name: &str, text: &str) {
    c.tab();
    c.field("nome risposta", tr!("Nome"), tr!("Nome, per esempio “Invio del preventivo”"), name).area(
        "testo risposta",
        tr!("Testo della risposta"),
        text,
    );
    c.caption(tr!("Si compilano da soli: {0}", fields()));
    c.icon_button("tasto", "", tr!("Salva"), move |a| {
        let body = json!({"name": typed("nome risposta").trim(), "html": html_of(&typed("testo risposta"))});
        let (m, route) = if id.is_empty() {
            ("POST", "api/replies".into())
        } else {
            ("PUT", format!("api/replies/{}", crate::api::escape(&id)))
        };
        sheet::submit(a, m, route, body, draw, |a, _| {
            clear(OPEN);
            sheet::ask(a, "api/replies", "risposte", draw)
        })
    });
    c.icon_button("tasto2", "", tr!("Annulla"), |a| {
        clear(OPEN);
        draw(a)
    });
    c.tab();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_what_is_plain() {
        let t = "Ciao {{destinatario}},\n\nsì & no: <ok>";
        assert_eq!(plain(&html_of(t)).as_deref(), Some(t));
        assert_eq!(plain("<div>uno<br>due</div><div><br /></div><p>tre</p>").as_deref(), Some("uno\ndue\n\ntre"));
        assert!(plain("<div><b>uno</b></div>").is_none() && plain("<div style=\"color:red\">uno</div>").is_none());
    }
    #[test]
    fn beginnings() {
        assert_eq!(begins("<div>Ciao <b>Ada</b>,</div><div>a &amp; b</div>"), "Ciao Ada , a & b");
        assert!(begins(&"parola ".repeat(40)).ends_with('…') && begins(&"parola ".repeat(40)).chars().count() < 95);
        assert!(fields().starts_with("{{destinatario}}"));
    }
}

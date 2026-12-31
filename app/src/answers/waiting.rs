//! The messages sent that nobody has answered yet: their page, reached from the menu, and after how many days to be told. As AwaitedDialog.tsx on the site.
use crate::{
    C,
    api::escape,
    app::{App, entry},
    dates,
    more::{has_many_mailboxes, mailbox_name, moment, people},
    sheet::{self, Card, Entry, fetched, list, text_of},
};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

pub const DAYS: [i64; 5] = [1, 2, 3, 7, 14];
const DAY: i64 = 86_400_000;
/// An older server has none of this: ready-made replies, answers awaited, the automatic one, summaries, the settings in a file.
pub fn supported(a: &App) -> bool {
    crate::state::has(a.p.borrow().io["version"].as_str().unwrap_or(""), (1, 30), (99, 0))
}
pub fn days_name(n: i64) -> String {
    match n {
        1 => tr!("Un giorno"),
        7 => tr!("Una settimana"),
        14 => tr!("Due settimane"),
        n => tr!("{0} giorni", n),
    }
}
/// So many days after it leaves.
pub fn answer_by(leaves: i64, days: i64) -> Option<String> {
    (days > 0).then(|| dates::iso(leaves + days * DAY))
}

pub fn open(a: &Rc<App>) {
    sheet::open(a, "attesa");
    let l = a.p.borrow().awaited.clone();
    sheet::put("attesa", json!({"messages": l}));
    draw(a);
    sheet::ask(a, "api/awaited", "attesa", draw)
}
fn describe(x: &Value) -> String {
    let until = dates::instant(text_of(x, "until")).map(dates::when_due).unwrap_or_default();
    if x["late"] == true { tr!("Nessuno ha risposto entro {0}", until) } else { tr!("Ti avviso {0}", until) }
}
fn draw(a: &Rc<App>) {
    let l = list(&fetched("attesa").unwrap_or_default()["messages"]);
    let news = a.p.borrow().awaited != l;
    if news {
        a.p.borrow_mut().awaited = l.clone();
        a.folders()
    }
    let mut c = Card::new(tr!("Aspetto risposta"));
    c.tab();
    c.caption(tr!("I messaggi spediti con la clessidra. Quando qualcuno risponde escono da soli da questo elenco; le risposte automatiche non contano."));
    c.mistakes();
    c.error(sheet::typed("errore attesa"));
    if l.is_empty() {
        c.caption(tr!("Non aspetti nessuna risposta. Per farlo tocca la clessidra mentre scrivi un messaggio."));
    }
    c.tab();
    let (danger, muted) = {
        let k = a.f.global::<C>();
        (k.get_danger(), k.get_muted())
    };
    for x in l.into_iter().take(300) {
        let late = x["late"] == true;
        let mut hint = vec![
            tr!("A: {0}", people(&x["to"]).iter().map(|p| p.view()).collect::<Vec<_>>().join(", ")),
            moment(text_of(&x, "sentAt")),
        ];
        if has_many_mailboxes(a) {
            hint.push(mailbox_name(a, text_of(&x, "accountId")))
        }
        let subject = if text_of(&x, "subject").trim().is_empty() {
            tr!("(senza oggetto)")
        } else {
            text_of(&x, "subject").into()
        };
        let route = format!("api/awaited/{}", escape(text_of(&x, "id")));
        let (see, later, enough) = (format!("{route}/open"), route.clone(), route);
        c.entry(
            Entry::of(subject)
                .hint(format!("{}\n{}", hint.join(" · "), describe(&x)))
                .glyph(if late { "i_warning" } else { "i_hourglass" })
                .tint(if late { danger } else { muted })
                .tap(move |a| {
                    let (api, see) = (a.api.clone(), see.clone());
                    a.run(async move { api.load(&see).await }, |a, r| match r {
                        Ok(v) => a.open_notice(text_of(&v, "url")),
                        Err(e) => a.mistake(&e),
                    })
                })
                .with_menu("", tr!("Aspetta ancora"), move |a, (x, y)| {
                    let route = later.clone();
                    a.open_menu(
                        x,
                        y,
                        DAYS.iter().map(|n| entry(&n.to_string(), "i_clock", days_name(*n))).collect(),
                        move |a, n| {
                            if let Some(t) =
                                n.parse().ok().and_then(|n| answer_by(chrono::Local::now().timestamp_millis(), n))
                            {
                                change(a, "PUT", route, json!({"until": t}))
                            }
                        },
                    )
                })
                .with("i_done", tr!("Non aspettare più"), move |a| change(a, "DELETE", enough.clone(), Value::Null)),
        );
    }
    c.show(a, "attesa");
}
/// The server answers with those still waiting.
fn change(a: &Rc<App>, method: &'static str, route: String, v: Value) {
    sheet::submit(a, method, route, v, draw, |_, v| sheet::put("attesa", v))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn until_when() {
        assert_eq!((answer_by(0, 0), answer_by(0, 3).as_deref()), (None, Some("1970-01-04T00:00:00.000Z")));
        assert_eq!(DAYS.map(days_name), ["Un giorno", "2 giorni", "3 giorni", "Una settimana", "Due settimane"]);
        let x = |late: bool| describe(&json!({"until": "2026-03-01T00:00:00Z", "late": late}));
        assert!(x(true).starts_with("Nessuno ha risposto entro ") && x(false).starts_with("Ti avviso "));
    }
}

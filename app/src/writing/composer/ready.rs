//! While writing: a ready-made reply where the cursor is, its details filled in by the server, and after how many days to be told that nobody has answered. As ReplyMenu.tsx and WaitMenu.tsx on the site.
use super::*;
use crate::waiting::{DAYS, days_name};

/// Those for the mailbox one writes from: id, name, whether it's shared.
pub(super) fn usable(v: &Value, mailbox: &str) -> Vec<(String, String, bool)> {
    let one = |x: &Value, shared: bool| (text_of(x, "id").to_string(), text_of(x, "name").to_string(), shared);
    let shared = list(&v["shared"]).into_iter().filter(|x| list(&x["accounts"]).iter().any(|c| c == mailbox));
    list(&v["own"]).iter().map(|x| one(x, false)).chain(shared.map(|x| one(&x, true))).collect()
}
pub(super) fn menu(a: &Rc<App>, at: f32) {
    let Some((round, mailbox)) = st(|s| (s.round, s.i.mailbox.clone())) else { return };
    let api = a.api.clone();
    a.run(async move { api.load("api/replies").await }, move |a, r| {
        if st(|s| s.round) != Some(round) {
            return;
        }
        let l = match r {
            Ok(v) => usable(&v, &mailbox),
            Err(e) => return a.mistake(&e),
        };
        if l.is_empty() {
            in_text();
            return a.say(&tr!("Non hai ancora risposte pronte: si scrivono nelle impostazioni, in “Risposte”."));
        }
        let choices = l
            .into_iter()
            .map(|(id, name, shared)| {
                let c = choice(&id, "i_ready", name);
                if shared { c.hint(tr!("condivisa§risposta")) } else { c }
            })
            .collect();
        panel(
            a,
            at,
            Panel { menu: true, heading: tr!("Quale risposta?"), choices, ..Default::default() },
            move |a, id, _| if id.is_empty() { in_text() } else { put(a, id, round) },
        );
    });
}
fn put(a: &Rc<App>, id: &str, round: u64) {
    let [to, _, _, subject] = fields(a);
    let (api, route) = (a.api.clone(), format!("api/replies/{}/text", escape(id)));
    let body = json!({"accountId": st(|s| s.i.mailbox.clone()), "to": to, "subject": subject});
    a.run(async move { api.submit("POST", &route, body).await }, move |a, r| {
        if st(|s| s.round) != Some(round) {
            return;
        }
        match r {
            Ok(v) => {
                V.with_borrow(|v| {
                    if let Some(v) = v {
                        let _ = v.v.focus();
                    }
                });
                js(&format!("posta.insertReply({})", text_js(text_of(&v, "html"))))
            }
            Err(e) => a.mistake(&e),
        }
    });
}
pub(super) fn wait(a: &Rc<App>, at: f32) {
    let now = st(|s| s.days).unwrap_or(0);
    let mut choices: Vec<_> = DAYS
        .iter()
        .map(|n| Choice { tick: *n == now, ..choice(&n.to_string(), "i_hourglass", days_name(*n)) })
        .collect();
    choices.push(Choice { tick: now == 0, ..choice("0", "i_close", tr!("Non avvisarmi")) });
    panel(
        a,
        at,
        Panel { menu: true, heading: tr!("Avvisarti se nessuno risponde entro…"), choices, ..Default::default() },
        |a, id, _| {
            if let Ok(n) = id.parse() {
                st(|s| s.days = n);
                a.f.set_s_wait(n > 0)
            }
            in_text()
        },
    );
}

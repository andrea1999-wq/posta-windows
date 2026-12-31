//! What a long conversation says, in short, by one's own assistant and only through the connector (MCP), as Summary.tsx on the site.
use crate::{
    api::escape,
    app::App,
    file,
    sheet::{self, Card, fetched, is_open, put, text_of},
};
use serde_json::{Value, json};
use std::{rc::Rc, time::Duration};

const EVERY: Duration = Duration::from_secs(2);
/// Shorter ones are read sooner than summed up.
const ENOUGH: usize = 3;
pub fn offered(a: &App, messages: usize) -> bool {
    messages >= ENOUGH && crate::waiting::supported(a)
}
fn route(id: &str) -> String {
    format!("api/writing-help/{}", escape(id))
}

/// All of the conversation open, from the oldest.
pub fn start(a: &Rc<App>) {
    let thread: Vec<Value> =
        a.opened.borrow().iter().flat_map(|r| r.thread.iter().map(|m| json!(m.mail_ref))).collect();
    let Some(first) = thread.first() else { return };
    let body = json!({
        "accountId": first["accountId"],
        "task": "summary",
        "written": "",
        "wish": "",
        "about": null,
        "thread": thread,
    });
    a.submit("POST", "api/writing-help".into(), body, |a, v| {
        file::outside(text_of(&v, "url"));
        let id = text_of(&v, "id").to_string();
        sheet::open(a, "riassunto");
        put("richiesta", v);
        draw(a);
        follow(a, id)
    });
}
fn asked() -> Value {
    fetched("richiesta").unwrap_or_default()
}
/// Until it's there, or the page is closed: then the request doesn't stay on the server for an assistant to find.
fn follow(a: &Rc<App>, id: String) {
    let (api, to) = (a.api.clone(), route(&id));
    a.run(
        async move {
            tokio::time::sleep(EVERY).await;
            api.load(&to).await
        },
        move |a, r| {
            if !is_open("riassunto") || text_of(&asked(), "id") != id {
                return forget(a, &id);
            }
            let gone = matches!(&r, Err(crate::api::Error::Server { status: 404, .. }));
            match r {
                Ok(v) => {
                    let done = v["state"] == "done";
                    put("risposta", v);
                    draw(a);
                    if done { forget(a, &id) } else { follow(a, id) }
                }
                Err(e) if gone => {
                    sheet::set_typed("errore", e.explain());
                    draw(a)
                }
                Err(_) => follow(a, id),
            }
        },
    );
}
fn forget(a: &App, id: &str) {
    let (api, to) = (a.api.clone(), route(id));
    a.run(async move { api.submit("DELETE", &to, Value::Null).await }, |_, _| {})
}
fn draw(a: &Rc<App>) {
    let (asked, v) = (asked(), fetched("risposta").unwrap_or_default());
    let done = v["state"] == "done";
    let mut c = Card::new(if done { tr!("Riassunto di {0}", text_of(&v, "by")) } else { tr!("Riassunto") })
        .waiting(!done && !sheet::has("errore"));
    c.tab();
    c.mistakes();
    if done {
        let text = text_of(&v, "text").to_string();
        c.read_only(&text).icon_button("tasto2", "i_copy", tr!("Copia"), move |a| {
            a.f.invoke_copy(text.as_str().into());
            a.say(&tr!("Copiato"))
        });
        return c.show(a, "riassunto");
    }
    c.caption(if v["state"] == "read" {
        tr!("L’assistente sta scrivendo…")
    } else {
        tr!("Manda la richiesta nella pagina di Claude: il testo torna qui da solo.")
    });
    let (url, prompt) = (text_of(&asked, "url").to_string(), text_of(&asked, "prompt").to_string());
    c.icon_button("tasto", "i_outside", tr!("Apri Claude"), move |_| file::outside(&url));
    c.icon_button("tasto2", "i_copy", tr!("Copia la richiesta per un altro assistente"), move |a| {
        a.f.invoke_copy(prompt.as_str().into());
        a.say(&tr!("Copiata"))
    });
    c.icon_button("tasto2", "i_close", tr!("Annulla"), sheet::close);
    c.show(a, "riassunto");
}

//! Help while writing, from one's own assistant and only through the connector (MCP), as AssistantPanel.tsx on the site: Posta leaves the
//! request, the assistant reads it and hands back a text, and nothing changes in the message until one says so.
use super::*;

const EVERY: Duration = Duration::from_secs(2);
pub(super) struct Asked {
    id: String, url: String, prompt: String, /** Something was already written: what comes back takes its place. */ some: bool,
    at: Instant, busy: bool, read: bool, /** Its question is over the text now. */ shown: bool,
    /** The text and who wrote it, once there, and whether it was already shown. */ done: Option<(String, String)>, seen: bool,
}
pub(super) fn known(a: &App) -> bool { state::has(a.p.borrow().io["version"].as_str().unwrap_or(""), (1, 29), (99, 0)) }
fn api_of(id: &str) -> String { format!("api/writing-help/{}", q(id)) }
fn forget(a: &App, id: String) { let api = a.api.clone(); a.run(async move { api.submit("DELETE", &api_of(&id), Value::Null).await }, |_, _| {}) }

/// The button: a new request, or the one still open.
pub(super) fn start(a: &Rc<App>) {
    match st(|s| s.help.as_ref().map(|h| h.done.is_some())).flatten() { Some(true) => proposal(a), Some(false) => waiting(a), None => js("posta.mio()") }
}
/// The page said what is written so far.
pub(super) fn written(a: &Rc<App>, t: &str) { if st(|s| s.ready && !s.sending).unwrap_or(false) { question(a, t.into(), String::new(), String::new()) } }
fn question(a: &Rc<App>, text: String, wish: String, mistake: String) {
    let (some, answering) = (!text.trim().is_empty(), st(|s| s.i.reply_to_of.is_some()).unwrap_or(false));
    let mut choices = vec![];
    if some {
        choices.push(choice("meglio", "i_assistant", tr!("Scrivi meglio il mio testo")).look("first"));
        for (k, t) in shorter() { choices.push(choice(k, "i_write", t)) }
    }
    let reply = choice("scrivi", "i_reply", if answering { tr!("Scrivi una risposta") } else { tr!("Scrivi il messaggio") });
    choices.push(if some { reply } else { reply.look("first") });
    choices.push(choice("", "i_close", tr!("Annulla")));
    let label = if answering { tr!("Che cosa rispondere, se vuoi: “sì, ma giovedì”") } else { tr!("Che cosa vuoi dire, in due parole") };
    let note = if answering { tr!("L’assistente legge questa richiesta e il messaggio a cui rispondi. Non spedisce niente.") } else { tr!("L’assistente legge questa richiesta. Non spedisce niente.") };
    panel(a, 0.0, Panel { heading: tr!("Fatti aiutare dal tuo assistente"), mistake, fields: vec![Field { id: "voglio", label, value: wish, kind: "text" }], choices, note, ..Default::default() }, move |a, id, v| {
        let wish = s(v, "voglio").trim().to_string();
        match id { "" => in_text(), "scrivi" => ask(a, "reply", text, wish), "meglio" => ask(a, "improve", text, wish), k => { let w = shorter().into_iter().find(|x| x.0 == k).map(|x| x.1).unwrap_or_default(); ask(a, "improve", text, if wish.is_empty() { w } else { format!("{w}. {wish}") }) } }
    });
}
fn shorter() -> [(&'static str, String); 4] { [("breve", tr!("Più breve")), ("formale", tr!("Più formale")), ("cordiale", tr!("Più cordiale")), ("errori", tr!("Correggi solo gli errori"))] }
fn ask(a: &Rc<App>, task: &'static str, text: String, wish: String) {
    let Some((round, body)) = st(|s| (s.round, json!({"accountId": s.i.mailbox, "task": task, "written": text, "wish": wish, "about": s.i.reply_to_of}))) else { return };
    let api = a.api.clone();
    a.run(async move { api.submit("POST", "api/writing-help", body).await }, move |a, r| {
        let here = st(|s| s.round) == Some(round);
        match r {
            Ok(v) if !here => forget(a, s(&v, "id").into()),
            Ok(v) => {
                let t = |k: &str| sheet::s(&v, k).to_string();
                st(|s| s.help = Some(Asked { id: t("id"), url: t("url"), prompt: t("prompt"), some: !text.trim().is_empty(), at: Instant::now(), busy: false, read: false, shown: false, done: None, seen: false }));
                file::outside(&t("url"));
                waiting(a)
            }
            Err(Error::GoneOut) => {}
            Err(e) => if here { question(a, text, wish, e.explain()) }
        }
    });
}
fn waiting(a: &Rc<App>) {
    let Some((read, url, prompt)) = st(|s| s.help.as_mut().map(|h| { h.shown = true; (h.read, h.url.clone(), h.prompt.clone()) })).flatten() else { return };
    let caption = if read { tr!("L’assistente sta scrivendo…") } else { tr!("Manda la richiesta nella pagina di Claude: il testo torna qui da solo.") };
    let choices = vec![choice("apri", "i_outside", tr!("Apri Claude")).look("first"), choice("copia", "i_copy", tr!("Copia la richiesta per un altro assistente")), choice("basta", "i_close", tr!("Annulla"))];
    panel(a, 0.0, Panel { heading: tr!("Fatti aiutare dal tuo assistente"), caption, choices, ..Default::default() }, move |a, id, _| {
        st(|s| if let Some(h) = &mut s.help { h.shown = false });
        match id {
            "apri" => { file::outside(&url); waiting(a) }
            "copia" => { a.f.invoke_copy(prompt.as_str().into()); a.of(&tr!("Copiata")); waiting(a) }
            "basta" => { if let Some(h) = st(|s| s.help.take()).flatten() { forget(a, h.id) } in_text() }
            // One goes on writing: the answer shows itself when it comes.
            _ => in_text(),
        }
    });
}
fn proposal(a: &Rc<App>) {
    let Some((text, by, some)) = st(|s| s.help.as_mut().and_then(|h| { h.seen = true; h.done.clone().map(|(t, b)| (t, b, h.some)) })).flatten() else { return };
    let choices = vec![choice("usa", "i_done", if some { tr!("Usa al posto del mio testo") } else { tr!("Usa questo testo") }).look("first"), choice("ancora", "i_refresh", tr!("Chiedi di nuovo")), choice("", "i_close", tr!("Chiudi"))];
    panel(a, 0.0, Panel { heading: tr!("La proposta di {0}", by), text: text.clone(), choices, ..Default::default() }, move |a, id, _| {
        // Closed by mistake, the button shows it again.
        if id.is_empty() { return in_text() }
        if let Some(h) = st(|s| s.help.take()).flatten() { forget(a, h.id) }
        if id == "usa" { js(&format!("posta.riscrivi({})", text_js(&text))); in_text() } else { js("posta.mio()") }
    });
}
/// At every turn of the window: whether the assistant has answered.
pub(super) fn follow(a: &Rc<App>) {
    if st(|s| s.panel.is_none() || s.help.as_ref().is_some_and(|h| h.shown)).unwrap_or(false) && st(|s| !s.sending && s.help.as_ref().is_some_and(|h| h.done.is_some() && !h.seen)).unwrap_or(false) { return proposal(a) }
    let Some((id, round)) = st(|s| { let n = s.round; s.help.as_mut().filter(|h| !h.busy && h.done.is_none() && h.at.elapsed() > EVERY).map(|h| { h.busy = true; (h.id.clone(), n) }) }).flatten() else { return };
    let api = a.api.clone();
    let via = api_of(&id);
    a.run(async move { api.load(&via).await }, move |a, r| {
        if st(|s| s.round) != Some(round) { return }
        let gone = matches!(&r, Err(Error::Server { status: 404, .. }));
        // Whether the question now open is ours and has something new to say.
        let again = st(|s| {
            let h = s.help.as_mut().filter(|h| h.id == id)?;
            (h.busy, h.at) = (false, Instant::now());
            let v = r.as_ref().ok()?;
            match sheet::s(v, "state") {
                "done" => { h.done = Some((sheet::s(v, "text").into(), sheet::s(v, "by").into())); None }
                "read" if !h.read => { h.read = true; Some(h.shown) }
                _ => None,
            }
        }).flatten();
        if again == Some(true) { waiting(a) }
        if gone && let Err(e) = &r && let Some(h) = st(|s| s.help.take_if(|h| h.id == id)).flatten() { if h.shown { js("posta.scegli('')") } a.mistake(e) }
    });
}

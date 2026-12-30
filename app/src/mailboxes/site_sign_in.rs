//! "Continue with Google" or "with Microsoft": one signs in on their site, in a private window of the real browser, and meanwhile waits here.
use crate::{app::{App, then}, sheet::{self, Card, c_e, s}};
use serde_json::Value;
use std::{rc::Rc, time::Duration};

#[derive(Clone, Copy, PartialEq)]
pub enum What { Mail, Calendars, File }
pub fn label(who: &str) -> &'static str { if who == "google" { "Google" } else { "Microsoft" } }
/// `fatto` gets the server's warning, if any. While waiting the button becomes a note.
pub fn push(c: &mut Card, who: &'static str, what: What, mut store: Value, redraw: fn(&Rc<App>), done: fn(&Rc<App>, Option<String>)) {
    match what { What::Calendars => store["calendar"] = true.into(), What::File => store["files"] = true.into(), What::Mail => {} }
    let normal = tr!("Usa il browser normale");
    if c_e("aspetto") {
        c.caption(tr!("Ti aspetto: finisci l'accesso nella pagina di {0}.", label(who))).icon_button("tasto2", "", tr!("Ricomincia"), move |a| { sheet::remove("aspetto"); redraw(a) });
        // The same page, if the private window didn't open or isn't wanted after all.
        c.icon_button("tasto2", "i_outside", normal, |_| crate::file::outside(&sheet::v("pagina sito")));
    } else {
        let start = move |private: bool| { let store = store.clone(); move |a: &Rc<App>| {
            sheet::remove("errore sito");
            sheet::submit(a, "POST", format!("api/oauth/{who}/start"), store.clone(), redraw, move |a, r| {
                let (id, page) = (s(&r, "id").to_string(), s(&r, "url"));
                sheet::write_down("aspetto", &id); sheet::write_down("pagina sito", page);
                if private { crate::private_window::open(page) } else { crate::file::outside(page) }
                watch(a, who, id, redraw, done)
            });
        } };
        c.icon_button("tasto", if who == "google" { "i_google" } else { "i_microsoft" }, tr!("Continua con {0}", label(who)), start(true));
        c.caption(tr!("Si apre in una finestra privata: l’account non resta nel browser.")).icon_button("tasto2", "", normal, start(false));
        c.caption(match what { What::File => tr!("Si apre il sito di {0} e ti chiede il permesso per i file, separato da quello per la posta.", label(who)), What::Calendars => tr!("Si apre il sito di Google e ti chiede il permesso per i calendari, separato da quello per la posta."), _ if who == "google" => tr!("Si apre il sito di Google: Posta non vede la tua password."), _ => tr!("Si apre il sito di Microsoft: Posta non vede la tua password. Con una casella di lavoro può servire il via libera di chi gestisce l’azienda.") });
    }
    c.error(sheet::v("errore sito"));
    if who == "google" { c.caption(format!("{} {}\n1. {}\n2. {}\n3. {}", tr!("Google dirà che l’app non è verificata o non è sicura: è normale."), tr!("L’app l’ha creata chi gestisce questo server e Google non l’ha controllata. Se ti fidi di chi lo gestisce, vai avanti così:"), tr!("Premi «Avanzate», in piccolo sotto l’avviso."), tr!("Premi «Apri Posta (non sicura)». Al posto di Posta può esserci un altro nome, quello dato all’app."), tr!("Lascia tutte le spunte e premi «Continua»."))); }
}
fn watch(a: &Rc<App>, who: &'static str, id: String, redraw: fn(&Rc<App>), done: fn(&Rc<App>, Option<String>)) {
    let api = a.api.clone();
    a.rt.spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let r = api.load(&format!("api/oauth/{who}/start/{}", crate::api::q(&id))).await;
            let status = r.as_ref().map(|r| s(r, "state").to_string()).unwrap_or_default();
            let (up, id2) = (tokio::sync::oneshot::channel(), id.clone());
            let (says, hears) = up;
            then(move |a| {
                let own = sheet::v("aspetto") == id2;
                let _ = says.send(own);
                if !own { return }
                let r = r.unwrap_or_default();
                match status.as_str() { "done" => { sheet::remove("aspetto"); sheet::write_down("casella nuova", s(&r, "accountId")); done(a, r["warning"].as_str().map(Into::into)) } "error" => { sheet::remove("aspetto"); sheet::write_down("errore sito", r["error"].as_str().map_or_else(|| tr!("Accesso non riuscito."), Into::into)); redraw(a) } _ => {} }
            });
            // Nobody waits any more, or it's over.
            if !hears.await.unwrap_or(false) { return }
        }
    });
}

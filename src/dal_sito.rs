//! "Continue with Google" or "with Microsoft": one signs in on their site, in the real browser, and meanwhile waits here.
use crate::{app::{App, poi}, foglio::{self, Carta, c_e, s}};
use serde_json::Value;
use std::{rc::Rc, time::Duration};

#[derive(Clone, Copy, PartialEq)]
pub enum Che { Posta, Calendari, File }
pub fn nome(chi: &str) -> &'static str { if chi == "google" { "Google" } else { "Microsoft" } }
/// `fatto` gets the server's warning, if any. While waiting the button becomes a note.
pub fn pulsante(c: &mut Carta, chi: &'static str, che: Che, mut dati: Value, ridisegna: fn(&Rc<App>), fatto: fn(&Rc<App>, Option<String>)) {
    match che { Che::Calendari => dati["calendar"] = true.into(), Che::File => dati["files"] = true.into(), Che::Posta => {} }
    if c_e("aspetto") {
        c.testo(tr!("Ti aspetto: finisci l'accesso nella pagina di {0}.", nome(chi))).tasto("tasto2", "", tr!("Ricomincia"), move |a| { foglio::togli("aspetto"); ridisegna(a) });
    } else {
        c.tasto("tasto", if chi == "google" { "i_google" } else { "i_microsoft" }, tr!("Continua con {0}", nome(chi)), move |a| {
            foglio::togli("errore sito");
            foglio::manda(a, "POST", format!("api/oauth/{chi}/start"), dati.clone(), ridisegna, move |a, r| { let id = s(&r, "id").to_string(); foglio::scrivi("aspetto", &id); crate::file::fuori(s(&r, "url")); guarda(a, chi, id, ridisegna, fatto) });
        });
        c.testo(match che { Che::File => tr!("Si apre il sito di {0} e ti chiede il permesso per i file, separato da quello per la posta.", nome(chi)), Che::Calendari => tr!("Si apre il sito di Google e ti chiede il permesso per i calendari, separato da quello per la posta."), _ if chi == "google" => tr!("Si apre il sito di Google: Posta non vede la tua password."), _ => tr!("Si apre il sito di Microsoft: Posta non vede la tua password. Con una casella di lavoro può servire il via libera di chi gestisce l’azienda.") });
    }
    c.errore(foglio::v("errore sito"));
    if chi == "google" { c.testo(format!("{} {}\n1. {}\n2. {}\n3. {}", tr!("Google dirà che l’app non è verificata o non è sicura: è normale."), tr!("L’app l’ha creata chi gestisce questo server e Google non l’ha controllata. Se ti fidi di chi lo gestisce, vai avanti così:"), tr!("Premi «Avanzate», in piccolo sotto l’avviso."), tr!("Premi «Apri Posta (non sicura)». Al posto di Posta può esserci un altro nome, quello dato all’app."), tr!("Lascia tutte le spunte e premi «Continua»."))); }
}
fn guarda(a: &Rc<App>, chi: &'static str, id: String, ridisegna: fn(&Rc<App>), fatto: fn(&Rc<App>, Option<String>)) {
    let api = a.api.clone();
    a.rt.spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let r = api.leggi(&format!("api/oauth/{chi}/start/{}", crate::api::q(&id))).await;
            let stato = r.as_ref().map(|r| s(r, "state").to_string()).unwrap_or_default();
            let (su, id2) = (tokio::sync::oneshot::channel(), id.clone());
            let (dice, sente) = su;
            poi(move |a| {
                let mio = foglio::v("aspetto") == id2;
                let _ = dice.send(mio);
                if !mio { return }
                let r = r.unwrap_or_default();
                match stato.as_str() { "done" => { foglio::togli("aspetto"); fatto(a, r["warning"].as_str().map(Into::into)) } "error" => { foglio::togli("aspetto"); foglio::scrivi("errore sito", r["error"].as_str().map_or_else(|| tr!("Accesso non riuscito."), Into::into)); ridisegna(a) } _ => {} }
            });
            // Nobody waits any more, or it's over.
            if !sente.await.unwrap_or(false) { return }
        }
    });
}

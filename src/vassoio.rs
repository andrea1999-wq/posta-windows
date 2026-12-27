//! The icon next to the clock: how much there is to read, and the few things one does without opening the window.
use crate::{Vassoio, app::App, avvio, blocco};
use slint::{ComponentHandle, Image};
use std::{cell::RefCell, rc::Rc};

thread_local!(static V: RefCell<Option<Vassoio>> = Default::default());
fn icona(nuova: bool) -> Image { Image::load_from_data(if nuova { include_bytes!("../icons/vassoio-nuova.png") } else { include_bytes!("../icons/vassoio.png") }, None).unwrap_or_default() }

pub fn prepara(a: &Rc<App>) {
    let v = match Vassoio::new() { Ok(v) => v, Err(e) => return eprintln!("icona vicino all'orologio: {e}") };
    v.set_icon(icona(false)); v.set_tooltip("Posta".into());
    v.on_fai(|q| crate::app::poi(move |a| match q.as_str() {
        "apri" => a.davanti(),
        "scrivi" => { a.davanti(); if a.f.get_schermata() == "posta" { crate::scrivi::nuovo(a) } }
        "avvisi" => { a.dati.cambia(|i| i.avvisi = !i.avvisi); aggiorna(a) }
        "avvio" => { if let Err(e) = avvio::cambia(!avvio::col_pc()) { a.di(&e.to_string()) } aggiorna(a) }
        "hello" => { a.davanti(); blocco::cambia(a, !a.dati.leggi().blocco) }
        "aggiorna" => crate::aggiorna::cerca_ora(),
        _ => { let _ = slint::quit_event_loop(); }
    }));
    V.set(Some(v));
    aggiorna(a);
    V.with_borrow(|v| if let Some(v) = v { let _ = v.show(); });
}
/// Texts in today's language, and ticks as things are.
pub fn aggiorna(a: &App) {
    let i = a.dati.leggi();
    V.with_borrow(|v| { let Some(v) = v else { return };
        v.set_t_apri(tr!("Apri Posta").into()); v.set_t_scrivi(tr!("Scrivi").into()); v.set_t_avvisi(tr!("Avvisi di posta nuova").into()); v.set_t_avvio(tr!("Avvia insieme al PC").into()); v.set_t_hello(tr!("Chiedi Windows Hello per aprire").into());
        v.set_t_aggiorna(tr!("Cerca aggiornamenti ({0})", env!("CARGO_PKG_VERSION")).into()); v.set_t_esci(tr!("Esci").into());
        v.set_avvisi(i.avvisi); v.set_avvio(avvio::col_pc()); v.set_hello(i.blocco); v.set_con_hello(cfg!(windows)); });
}
pub fn numero(n: i64) {
    thread_local!(static PRIMA: std::cell::Cell<i64> = const { std::cell::Cell::new(-1) });
    if PRIMA.replace(n) == n { return }
    V.with_borrow(|v| { let Some(v) = v else { PRIMA.set(-1); return };
        v.set_icon(icona(n > 0));
        v.set_tooltip(match n { ..=0 => "Posta".into(), 1 => tr!("Posta: un messaggio da leggere").into(), n => tr!("Posta: {0} messaggi da leggere", n).into() }); });
}

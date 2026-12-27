#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[macro_use]
mod lingua;
mod api;
mod buio;
mod conversazioni;
mod dati;
mod documento;
mod filtri;
mod pagina;
mod rete;
mod scorta;
mod stato;
mod tempo;
use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::{cell::RefCell, rc::Rc, time::Duration};
slint::include_modules!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The web view needs X11: under Wayland both go through XWayland.
    #[cfg(target_os = "linux")]
    { unsafe { std::env::set_var("GDK_BACKEND", "x11") }; gtk::init()?; }
    let f = Finestra::new()?;
    f.set_righe(ModelRc::new(VecModel::from((1..500).map(|n| SharedString::from(format!("Messaggio di prova {n}"))).collect::<Vec<_>>())));
    f.show()?;
    let vista: Rc<RefCell<Option<pagina::Pagina>>> = Default::default();
    let giro = Timer::default();
    let (debole, v, mut prima) = (f.as_weak(), vista.clone(), (0f32, 0f32, 0f32, 0f32));
    giro.start(TimerMode::Repeated, Duration::from_millis(16), move || {
        #[cfg(target_os = "linux")]
        while gtk::events_pending() { gtk::main_iteration_do(false); }
        let Some(f) = debole.upgrade() else { return };
        let ora = (f.get_mail_x(), f.get_mail_y(), f.get_mail_w(), f.get_mail_h());
        if ora == prima || ora.2 < 10.0 { return }
        prima = ora;
        let mut v = v.borrow_mut();
        match v.as_ref() {
            Some(p) => p.sposta(ora),
            None => match pagina::Pagina::nuova(&f, ora, "<!doctype html><meta charset=utf-8><body style='font:18px sans-serif;background:#fff'><h1 style='color:#c2185b'>Mail HTML</h1><p>Testo <b>impaginato</b> dentro la finestra.</p><table border=1><tr><td>uno<td>due</table><script>document.body.innerHTML='SCRIPT ATTIVI'</script>", |u| println!("fuori: {u}")) {
                Ok(p) => { println!("pagina pronta"); *v = Some(p) }
                Err(e) => eprintln!("pagina: {e}"),
            },
        }
    });
    slint::run_event_loop()?;
    Ok(())
}

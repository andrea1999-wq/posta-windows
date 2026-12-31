//! The icon next to the clock: how much there is to read, and the few things one does without opening the window.
use crate::{Tray, app::App, lock, startup};
use slint::Image;
use std::{cell::RefCell, rc::Rc};

thread_local!(static V: RefCell<Option<Tray>> = Default::default());
fn glyph(new: bool) -> Image {
    Image::load_from_data(
        if new { include_bytes!("../../icons/tray-new.png") } else { include_bytes!("../../icons/tray.png") },
        None,
    )
    .unwrap_or_default()
}

pub fn prepare(a: &Rc<App>) {
    let v = match Tray::new() {
        Ok(v) => v,
        Err(e) => return eprintln!("icona vicino all'orologio: {e}"),
    };
    v.set_glyph(glyph(false));
    v.set_suggestion("Posta".into());
    v.on_run(|q| crate::app::then(move |a| run(a, &q)));
    V.set(Some(v));
    update(a);
    V.with_borrow(|v| {
        if let Some(v) = v {
            let _ = v.show();
        }
    });
}
pub fn run(a: &Rc<App>, what: &str) {
    match what {
        "apri" => a.front(),
        "scrivi" => {
            a.front();
            if a.f.get_screen() == "posta" {
                crate::composer::new_message(a)
            }
        }
        "avvisi" => {
            a.store.change(|i| i.notices = !i.notices);
            update(a);
            crate::notice_settings::notices_changed(a)
        }
        "avvio" => {
            if let Err(e) = startup::change(if startup::at_start() == startup::Start::No {
                startup::Start::Hidden
            } else {
                startup::Start::No
            }) {
                a.say(&e.to_string())
            }
            update(a)
        }
        "hello" => {
            a.front();
            lock::change(a, !a.store.load().lock)
        }
        "aggiorna" => crate::update::search_now(),
        _ => {
            let _ = slint::quit_event_loop();
        }
    }
}
/// Texts in today's language, and ticks as things are.
pub fn update(a: &App) {
    let i = a.store.load();
    V.with_borrow(|v| {
        let Some(v) = v else { return };
        v.set_t_open(tr!("Apri Posta").into());
        v.set_t_write(tr!("Scrivi").into());
        v.set_t_notices(tr!("Disabilita notifiche").into());
        v.set_t_startup(tr!("Avvia insieme al PC").into());
        v.set_t_hello(tr!("Chiedi Windows Hello per aprire").into());
        v.set_t_update(tr!("Cerca aggiornamenti ({0})", env!("CARGO_PKG_VERSION")).into());
        v.set_t_leave(tr!("Esci").into());
        v.set_silent(!i.notices);
        v.set_startup(startup::at_start() != startup::Start::No);
        v.set_hello(i.lock);
        v.set_with_hello(cfg!(windows));
    });
}
pub fn number(n: i64) {
    thread_local!(static BEFORE: std::cell::Cell<i64> = const { std::cell::Cell::new(-1) });
    if BEFORE.replace(n) == n {
        return;
    }
    V.with_borrow(|v| {
        let Some(v) = v else {
            BEFORE.set(-1);
            return;
        };
        v.set_glyph(glyph(n > 0));
        v.set_suggestion(match n {
            ..=0 => "Posta".into(),
            1 => tr!("Posta: un messaggio da leggere").into(),
            n => tr!("Posta: {0} messaggi da leggere", n).into(),
        });
    });
}

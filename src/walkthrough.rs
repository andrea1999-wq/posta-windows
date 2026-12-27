//! Only in the builds for trying things out: the program walks through its own screens (POSTA_PC_PASSI, "name:command argument"
//! separated by ";"), leaving a file for each so that whoever watches can take a picture. See `tests/screenshots.sh`.
use crate::app::{App, then};
use std::{rc::Rc, time::Duration};

pub fn walk(a: &Rc<App>) {
    let Ok(steps_done) = std::env::var("POSTA_PC_PASSI") else { return };
    let place = std::path::PathBuf::from(std::env::var("POSTA_PC_SEGNI").unwrap_or(".".into()));
    a.rt.spawn(async move {
        tokio::time::sleep(Duration::from_secs(3)).await;
        for p in steps_done.split(';').map(str::trim).filter(|p| !p.is_empty()) {
            let (label, what_is) = p.split_once(':').unwrap_or((p, ""));
            let (c, arg) = what_is.split_once(' ').unwrap_or((what_is, ""));
            println!("passo {label}: {what_is}");
            let (c, arg) = (c.to_string(), arg.to_string());
            then(move |a| run(a, &c, &arg));
            tokio::time::sleep(Duration::from_millis(2500)).await;
            let f = place.join(format!("{label}.vai"));
            let _ = std::fs::write(&f, "");
            // Until the picture is taken.
            for _ in 0..100 { if !f.exists() { break } tokio::time::sleep(Duration::from_millis(100)).await }
        }
        let _ = std::fs::write(place.join("finito"), "");
        then(|_| { let _ = slint::quit_event_loop(); });
    });
}
fn run(a: &Rc<App>, c: &str, arg: &str) {
    let f = &a.f;
    match c {
        "collega" => f.invoke_link_up(arg.into()),
        "entra" => f.invoke_enter("prova".into(), "prova".into(), "".into()),
        "apri" => f.invoke_open(arg.parse().unwrap_or(0), false),
        "destro" => f.invoke_row_context(arg.parse().unwrap_or(0), 420.0, 260.0),
        "chiudi" => { f.set_menu_is_open(false); f.set_search_open(false); f.set_question_open(false); crate::more::close(a) }
        "ricerca" => { f.invoke_focus_search(); f.set_search(arg.into()); f.invoke_searching(arg.into()) }
        "cerca" => f.invoke_search_now(arg.into()),
        "tutto" => f.invoke_close_search(),
        "tema" => a.preference("theme", arg.into()),
        "lingua" => a.preference("language", arg.into()),
        "rispondi" => f.invoke_command("rispondi".into(), 0.0, 0.0),
        "archivia" => f.invoke_command("archivia".into(), 0.0, 0.0),
        "scrivi" => crate::composer::newer(a),
        // The message being written: "campo a ida", "testo Ciao", "componi invia".
        "campo" => if let Some((k, t)) = arg.split_once(' ') { match k { "a" => f.set_s_a(t.into()), "cc" => f.set_s_cc(t.into()), _ => f.set_s_subject(t.into()) } crate::composer::written(a, k, t) },
        "contatto" => crate::composer::contact(a, arg),
        "componi" => crate::composer::tap(a, arg, 700.0, 300.0),
        "editore" => println!("editore: {} lettere", crate::composer::try_out()),
        "altro" => crate::more::open(a, arg),
        x => crate::more::try_out(a, x, arg),
    }
}

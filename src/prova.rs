//! Only in the builds for trying things out: the program walks through its own screens (POSTA_PC_PASSI, "name:command argument"
//! separated by ";"), leaving a file for each so that whoever watches can take a picture. See `prove/foto.sh`.
use crate::app::{App, poi};
use std::{rc::Rc, time::Duration};

pub fn cammina(a: &Rc<App>) {
    let Ok(passi) = std::env::var("POSTA_PC_PASSI") else { return };
    let dove = std::path::PathBuf::from(std::env::var("POSTA_PC_SEGNI").unwrap_or(".".into()));
    a.rt.spawn(async move {
        tokio::time::sleep(Duration::from_secs(3)).await;
        for p in passi.split(';').map(str::trim).filter(|p| !p.is_empty()) {
            let (nome, cosa) = p.split_once(':').unwrap_or((p, ""));
            let (c, arg) = cosa.split_once(' ').unwrap_or((cosa, ""));
            println!("passo {nome}: {cosa}");
            let (c, arg) = (c.to_string(), arg.to_string());
            poi(move |a| fai(a, &c, &arg));
            tokio::time::sleep(Duration::from_millis(2500)).await;
            let f = dove.join(format!("{nome}.vai"));
            let _ = std::fs::write(&f, "");
            // Until the picture is taken.
            for _ in 0..100 { if !f.exists() { break } tokio::time::sleep(Duration::from_millis(100)).await }
        }
        let _ = std::fs::write(dove.join("finito"), "");
        poi(|_| { let _ = slint::quit_event_loop(); });
    });
}
fn fai(a: &Rc<App>, c: &str, arg: &str) {
    let f = &a.f;
    match c {
        "collega" => f.invoke_collega(arg.into()),
        "entra" => f.invoke_entra("prova".into(), "prova".into(), "".into()),
        "apri" => f.invoke_apri(arg.parse().unwrap_or(0), false),
        "destro" => f.invoke_destro_riga(arg.parse().unwrap_or(0), 420.0, 260.0),
        "chiudi" => { f.set_menu_aperto(false); f.set_ricerca_aperta(false); f.set_domanda_aperta(false); crate::altro::chiudi(a) }
        "ricerca" => { f.invoke_fuoco_ricerca(); f.set_cerca(arg.into()); f.invoke_cercando(arg.into()) }
        "cerca" => f.invoke_cerca_ora(arg.into()),
        "tutto" => f.invoke_chiudi_ricerca(),
        "tema" => a.preferenza("theme", arg.into()),
        "lingua" => a.preferenza("language", arg.into()),
        "rispondi" => f.invoke_comando("rispondi".into(), 0.0, 0.0),
        "archivia" => f.invoke_comando("archivia".into(), 0.0, 0.0),
        "scrivi" => crate::scrivi::nuovo(a),
        // The message being written: "campo a ida", "testo Ciao", "componi invia".
        "campo" => if let Some((k, t)) = arg.split_once(' ') { match k { "a" => f.set_s_a(t.into()), "cc" => f.set_s_cc(t.into()), _ => f.set_s_oggetto(t.into()) } crate::scrivi::scritto(a, k, t) },
        "contatto" => crate::scrivi::contatto(a, arg),
        "componi" => crate::scrivi::tocco(a, arg, 700.0, 300.0),
        "editore" => println!("editore: {} lettere", crate::scrivi::prova()),
        "altro" => crate::altro::apri(a, arg),
        x => crate::altro::prova(a, x, arg),
    }
}

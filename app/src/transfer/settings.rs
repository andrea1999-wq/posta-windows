//! The section "Esporta e importa" of the settings: takes the mail of a mailbox away in a file, and puts it back. As TransferSettings.tsx.
use crate::{
    app::{App, then},
    files::{self, Arrived},
    more::number,
    settings::{card, show},
    sheet::{self, Card, ask, clear, fetched, list, set_typed, text_of, typed},
};
use serde_json::Value;
use slint::Timer;
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::Duration,
};

/// What the server asks for too.
const SHORTEST: usize = 8;
#[derive(Clone, Default)]
enum Sending {
    #[default]
    Nothing,
    Going {
        name: String,
        percent: u64,
        stop: Arc<AtomicBool>,
    },
    Locked {
        file: Arrived,
        wrong: bool,
    },
}
// Not in the page, which can be closed meanwhile. Second: an export asked for just now, being saved here.
thread_local!(static S: RefCell<(Sending, bool)> = RefCell::default());

pub fn open(a: &Rc<App>) {
    draw(a);
    refresh_while_running(a)
}
fn refresh_while_running(a: &Rc<App>) {
    ask(a, "api/transfers", "trasferimenti", |a| {
        draw(a);
        if is_running() {
            Timer::single_shot(Duration::from_secs(1), || {
                crate::app::with(|a| {
                    if is_page_open() {
                        refresh_while_running(a)
                    }
                })
            })
        }
    })
}
fn is_page_open() -> bool {
    sheet::is_open("impostazioni/trasferimenti")
}
fn is_running() -> bool {
    S.with_borrow(|x| x.1)
        || list(&fetched("trasferimenti").unwrap_or_default()).iter().any(|t| t["state"] == "running")
}
fn redraw(a: &Rc<App>) {
    if is_page_open() {
        draw(a)
    }
}

/// How it went, or how it is going, in one sentence.
fn said(t: &Value) -> String {
    let n = |k: &str| t[k].as_i64().unwrap_or(0);
    let export = t["kind"] == "export";
    let mut l =
        vec![if export { tr!("Esportati: {0}", number(n("done"))) } else { tr!("Importati: {0}", number(n("done"))) }];
    if !export && n("skipped") > 0 {
        l.push(tr!("già presenti: {0}", number(n("skipped"))))
    }
    if n("failed") > 0 {
        l.push(tr!("non riusciti: {0}", number(n("failed"))))
    }
    let count = l.join(", ");
    match text_of(t, "state") {
        "failed" => {
            let e = t["error"].as_str().map_or_else(|| tr!("Non riuscito"), Into::into);
            if n("done") + n("skipped") > 0 { format!("{e} {count}") } else { e }
        }
        "cancelled" => {
            format!("{} {count}", if export { tr!("Esportazione fermata.") } else { tr!("Importazione fermata.") })
        }
        "running" => format!("{}% · {count}", n("percent")),
        _ => count,
    }
}
fn status(a: &App, c: &mut Card, kind: &str, mailbox: &str) {
    let Some(t) = list(&fetched("trasferimenti").unwrap_or_default()).into_iter().find(|t| t["kind"] == kind) else {
        return;
    };
    let other = if t["accountId"] == mailbox {
        String::new()
    } else {
        a.p.borrow()
            .mailboxes
            .iter()
            .find(|c| t["accountId"] == c.id.as_str())
            .map(|c| format!(" ({})", c.view()))
            .unwrap_or_default()
    };
    let text = format!("{}{other}", said(&t));
    if t["state"] == "failed" {
        c.error(text);
    } else {
        c.caption(text);
    }
    let id = crate::api::escape(text_of(&t, "id"));
    c.icon_button("tasto2", "", if t["state"] == "running" { tr!("Ferma") } else { tr!("Chiudi") }, move |a| {
        sheet::submit(a, "DELETE", format!("api/transfers/{id}"), Value::Null, draw, |a, _| refresh_while_running(a))
    });
}
pub fn draw(a: &Rc<App>) {
    let mut c = card(a, "trasferimenti");
    c.mistakes();
    c.tab();
    let boxes: Vec<(String, String)> = a
        .p
        .borrow()
        .mailboxes
        .iter()
        .map(|c| (c.id.clone(), if c.name.is_empty() { c.email.clone() } else { format!("{} – {}", c.name, c.email) }))
        .collect();
    let Some(first) = boxes.first() else {
        c.caption(tr!("Collega prima una casella."));
        crate::options::draw(a, &mut c);
        return show(c, a, "trasferimenti");
    };
    let mailbox = boxes.iter().find(|b| b.0 == typed("casella da portare")).unwrap_or(first).0.clone();
    if boxes.len() > 1 {
        c.chosen(tr!("Casella"), boxes, &mailbox, |a, k| {
            for x in ["esporta da", "importa in"] {
                clear(x)
            }
            set_typed("casella da portare", k);
            draw(a)
        });
    }
    let folders: Vec<(String, String)> =
        a.p.borrow()
            .mailboxes
            .iter()
            .find(|c| c.id == mailbox)
            .map(|c| {
                c.sorted()
                    .iter()
                    .map(|f| (f.path.clone(), if f.usage().is_empty() { f.path.clone() } else { f.label() }))
                    .collect()
            })
            .unwrap_or_default();
    let with = |t: String| std::iter::once((String::new(), t)).chain(folders.clone()).collect::<Vec<_>>();
    let running = |k: &str| {
        list(&fetched("trasferimenti").unwrap_or_default()).iter().any(|t| t["kind"] == k && t["state"] == "running")
    };

    c.tab();
    c.heading(tr!("Esporta")).chosen(tr!("Cartella"), with(tr!("Tutte le cartelle")), &typed("esporta da"), |a, k| {
        set_typed("esporta da", k);
        draw(a)
    });
    let locked = sheet::has("file con password");
    c.switch(tr!("Proteggi il file con una password"), "", locked, |a, yes| {
        for k in ["file con password", "password del file", "ripeti la password"] {
            clear(k)
        }
        if yes {
            set_typed("file con password", "1")
        }
        draw(a)
    });
    if locked {
        c.secret("password del file", tr!("Password del file"), "").secret(
            "ripeti la password",
            tr!("Ripeti la password"),
            "",
        );
    }
    if !running("export") && !S.with_borrow(|x| x.1) {
        let m = mailbox.clone();
        c.icon_button("tasto", "i_download", tr!("Esporta"), move |a| export(a, m.clone()));
    }
    status(a, &mut c, "export", &mailbox);
    c.caption(format!(
        "{} {}",
        tr!("Scarica uno ZIP con un file MBOX per cartella: lo leggono Posta, Thunderbird, Apple Mail e molti altri. Nella casella non cambia niente."),
        if locked {
            tr!("Senza la password non si apre, e se la perdi nessuno può recuperarla. Fuori da Posta serve un programma come 7-Zip: Windows da solo non ci riesce. I nomi delle cartelle restano leggibili.")
        } else {
            tr!("Il file non è cifrato: tienilo in un posto sicuro.")
        }
    ));

    c.tab();
    c.heading(tr!("Importa")).chosen(
        tr!("Cartella"),
        with(tr!("Nelle cartelle indicate dal file")),
        &typed("importa in"),
        |a, k| {
            set_typed("importa in", k);
            draw(a)
        },
    );
    match S.with_borrow(|x| x.0.clone()) {
        Sending::Going { name, percent, stop } => {
            c.caption(tr!("Carico {0}: {1}%. Tieni aperta Posta finché non è caricato.", name, percent));
            c.icon_button("tasto2", "", tr!("Ferma"), move |_| stop.store(true, Relaxed));
        }
        Sending::Locked { file, wrong } => {
            if wrong {
                c.error(tr!("Password sbagliata. Riprova."));
            } else {
                c.caption(tr!("{0} è protetto: scrivi la password del file.", file.name));
            }
            let f = file.clone();
            c.secret("password da importare", tr!("Password del file"), "").icon_button(
                "tasto",
                "",
                tr!("Importa"),
                move |a| {
                    let p = typed("password da importare");
                    if !p.is_empty() {
                        clear("password da importare");
                        begin(a, f.clone(), p)
                    }
                },
            );
            c.icon_button("tasto2", "", tr!("Annulla"), move |a| {
                set(Sending::Nothing);
                let (api, id) = (a.api.clone(), file.id.clone());
                a.rt.spawn(async move { files::throw_away(&api, &id).await });
                draw(a)
            });
        }
        Sending::Nothing => {
            if !running("import") {
                let m = mailbox.clone();
                c.icon_button("tasto", "i_attachment", tr!("Scegli il file"), move |a| import(a, m.clone()));
            }
            status(a, &mut c, "import", &mailbox)
        }
    }
    c.caption(format!(
        "{} {}",
        tr!("Va bene uno ZIP, un MBOX o un EML, anche da Thunderbird o Google Takeout. Le cartelle che mancano vengono create e i messaggi che ci sono già non si ripetono. Una volta caricato il file, puoi chiudere Posta."),
        tr!("Finché importa, il file resta sul server: si cancella appena ha finito.")
    ));
    crate::options::draw(a, &mut c);
    show(c, a, "trasferimenti");
}
fn set(x: Sending) {
    S.with_borrow_mut(|s| s.0 = x)
}
fn wrong(a: &Rc<App>, t: String) {
    set_typed("errore", t);
    draw(a)
}

/// What is wrong with the password chosen, if anything.
fn password_fault(one: &str, two: &str) -> Option<String> {
    if one.chars().count() < SHORTEST {
        Some(tr!("Almeno {0} caratteri.", SHORTEST))
    } else if one != two {
        Some(tr!("Le due password non coincidono"))
    } else {
        None
    }
}
fn export(a: &Rc<App>, mailbox: String) {
    clear("errore");
    let password = if sheet::has("file con password") {
        let p = typed("password del file");
        if let Some(t) = password_fault(&p, &typed("ripeti la password")) {
            return wrong(a, t);
        }
        p
    } else {
        String::new()
    };
    let name =
        a.p.borrow()
            .mailboxes
            .iter()
            .find(|c| c.id == mailbox)
            .map(|c| crate::file::safe_name(&format!("{}.zip", c.email)))
            .unwrap_or_default();
    let (api, folder, id) = (a.api.clone(), typed("esporta da"), crate::composer::at_random());
    a.run(
        async move {
            Ok(rfd::AsyncFileDialog::new()
                .set_file_name(name)
                .add_filter("ZIP", &["zip"])
                .save_file()
                .await
                .map(|f| f.path().to_path_buf()))
        },
        move |a, r| {
            let Ok(Some(to)) = r else { return };
            for k in ["file con password", "password del file", "ripeti la password"] {
                clear(k)
            }
            S.with_borrow_mut(|x| x.1 = true);
            let to2 = to.clone();
            a.run(async move { files::export(&api, &id, &mailbox, &folder, &password, &to2).await }, move |a, r| {
                S.with_borrow_mut(|x| x.1 = false);
                match r {
                    Ok(()) => {
                        let d = to.parent().map(|p| p.to_path_buf()).unwrap_or_default();
                        a.notify(
                            &tr!("Salvato: {0}", to.file_name().unwrap_or_default().to_string_lossy()),
                            Some((tr!("Apri la cartella"), Box::new(move |_| crate::file::open(&d)))),
                        )
                    }
                    // Stopped by hand, its state says so.
                    Err(crate::api::Error::Unreachable) => {}
                    Err(e) => a.mistake(&e),
                }
                if is_page_open() {
                    refresh_while_running(a)
                }
            });
            if is_page_open() {
                refresh_while_running(a)
            }
        },
    );
}
fn import(a: &Rc<App>, mailbox: String) {
    clear("errore");
    let folder = typed("importa in");
    a.run(
        async {
            Ok(rfd::AsyncFileDialog::new()
                .add_filter("ZIP, MBOX, EML", &["zip", "mbox", "mbx", "eml"])
                .add_filter(tr!("Tutti i file"), &["*"])
                .pick_file()
                .await
                .map(|f| f.path().to_path_buf()))
        },
        move |a, r| {
            let Ok(Some(f)) = r else { return };
            let (stop, name) =
                (Arc::new(AtomicBool::new(false)), f.file_name().unwrap_or_default().to_string_lossy().into_owned());
            let size = std::fs::metadata(&f).map_or(1, |m| m.len().max(1));
            set(Sending::Going { name, percent: 0, stop: stop.clone() });
            redraw(a);
            let mark = move |n: u64| {
                then(move |a| {
                    let new = S.with_borrow_mut(|x| match &mut x.0 {
                        Sending::Going { percent, .. } if *percent != n * 100 / size => {
                            *percent = n * 100 / size;
                            true
                        }
                        _ => false,
                    });
                    if new {
                        redraw(a)
                    }
                })
            };
            a.run(files::send(a.api.clone(), f, mailbox, folder, stop, mark), |a, r| {
                set(Sending::Nothing);
                match r {
                    Ok(Some(f)) => begin(a, f, String::new()),
                    Ok(None) => redraw(a),
                    Err(e) => {
                        if is_page_open() {
                            wrong(a, e.explain())
                        } else {
                            a.mistake(&e)
                        }
                    }
                }
            });
        },
    );
}
fn begin(a: &Rc<App>, f: Arrived, password: String) {
    let api = a.api.clone();
    let tried = !password.is_empty();
    let f2 = f.clone();
    a.run(async move { files::start(&api, &f2, &password).await }, move |a, r| {
        match r {
            Ok(true) => set(Sending::Nothing),
            Ok(false) => set(Sending::Locked { file: f, wrong: tried }),
            Err(e) => {
                set(Sending::Nothing);
                if is_page_open() { set_typed("errore", e.explain()) } else { a.mistake(&e) }
            }
        }
        if is_page_open() {
            open(a)
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn in_one_sentence() {
        let t = |k: &str, state: &str, error: Value| {
            said(&json!({
                "kind": k,
                "state": state,
                "error": error,
                "done": 1200,
                "skipped": 3,
                "failed": 1,
                "percent": 42,
            }))
        };
        assert_eq!(t("export", "running", Value::Null), "42% · Esportati: 1.200, non riusciti: 1");
        assert_eq!(
            t("import", "cancelled", Value::Null),
            "Importazione fermata. Importati: 1.200, già presenti: 3, non riusciti: 1"
        );
        assert!(t("import", "failed", "Spazio finito.".into()).starts_with("Spazio finito. Importati"));
        assert_eq!(said(&json!({"kind": "import", "state": "failed", "error": null, "done": 0})), "Non riuscito");
    }
    #[test]
    fn passwords() {
        assert!(
            password_fault("corta", "corta").is_some()
                && password_fault("abbastanza", "diversa").is_some()
                && password_fault("abbastanza", "abbastanza").is_none()
        )
    }
}

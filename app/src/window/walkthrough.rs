//! Only in the builds for trying things out: the program walks through its own screens (POSTA_APP_STEPS, "name:command argument"
//! separated by ";"), leaving a file for each so that whoever watches can take a picture. See `tests/screenshots.sh`.
use crate::app::{App, then};
use std::{rc::Rc, time::Duration};

pub fn walk(a: &Rc<App>) {
    let Ok(steps_done) = std::env::var("POSTA_APP_STEPS") else { return };
    let place = std::path::PathBuf::from(std::env::var("POSTA_APP_MARKS").unwrap_or(".".into()));
    a.rt.spawn(async move {
        tokio::time::sleep(Duration::from_secs(3)).await;
        for p in steps_done.split(';').map(str::trim).filter(|p| !p.is_empty()) {
            let (label, what_is) = p.split_once(':').unwrap_or((p, ""));
            let (c, arg) = what_is.split_once(' ').unwrap_or((what_is, ""));
            println!("passo {label}: {what_is}");
            let (c, arg) = (c.to_string(), arg.to_string());
            then(move |a| run(a, &c, &arg));
            tokio::time::sleep(Duration::from_millis(2500)).await;
            // The first web view of a machine can hold the window still for ten seconds: the next step would fall on the one before.
            while !answers_at_once().await {
                tokio::time::sleep(Duration::from_millis(2500)).await
            }
            let f = place.join(format!("{label}.vai"));
            let _ = std::fs::write(&f, "");
            // Until the picture is taken.
            for _ in 0..100 {
                if !f.exists() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(100)).await
            }
        }
        let _ = std::fs::write(place.join("finito"), "");
        then(|_| {
            let _ = slint::quit_event_loop();
        });
    });
}
/// Whether the window is free. After a minute it no longer matters: whoever watches has its own limit.
async fn answers_at_once() -> bool {
    let (up, heard) = tokio::sync::oneshot::channel();
    let asked = std::time::Instant::now();
    then(move |_| {
        let _ = up.send(());
    });
    tokio::time::timeout(Duration::from_secs(60), heard).await.is_err() || asked.elapsed() < Duration::from_millis(500)
}
/// Where a button of the page is on the screen, left in a file for whoever has the mouse.
fn click(a: &Rc<App>, what_is: &str) {
    use slint::{ComponentHandle, winit_030::WinitWindowAccessor};
    // The right button only does something of ours on Windows.
    let (what_is, right) = match what_is.strip_suffix(" destro") {
        Some(_) if !cfg!(windows) => return,
        Some(w) => (w, " destro"),
        None => match what_is.strip_suffix(" rotella") {
            Some(w) => (w, " rotella"),
            None => (what_is, ""),
        },
    };
    let f = &a.f;
    let (x, y, w, h) = (f.get_mail_x(), f.get_mail_y(), f.get_mail_w(), f.get_mail_h());
    let (x, y) = match what_is {
        "indietro" => (x + 32.0, y + 32.0),
        "altro" => (x + w - 36.0, y + 32.0),
        "voce" => (x + w - 150.0, y + 80.0),
        "pixel" => (x + w - 89.0, y + 134.0),
        "scudo" => (x + w - 181.0, y + 134.0),
        "sfondo" => (x + w - 135.0, y + 134.0),
        "nomi" => (x + 100.0, y + 128.0),
        "rispondi" => (x + w - 60.0, y + h - 37.0),
        "allegato" => (x + 90.0, y + 180.0),
        _ => (x + w / 4.0, y + h * 0.75),
    };
    // Under the text being written: the clock, after the button that sends.
    // A button of the notification, drawn by its own window: at its bottom, on the left.
    if what_is == "avviso" {
        println!("fuoco prima: {:?}", f.window().with_winit_window(|w| w.has_focus()));
        let Some((x, y, w, h)) = crate::popups::position() else { return println!("nessun avviso sullo schermo") };
        let _ = std::fs::write(
            std::path::PathBuf::from(std::env::var("POSTA_APP_MARKS").unwrap_or(".".into())).join("mouse"),
            format!("{} {}", x + w as i32 / 6, y + h as i32 - 36),
        );
        return;
    }
    let (x, y) = if what_is == "orologio" {
        (f.get_editor_x() + 142.0, f.window().size().height as f32 / f.window().scale_factor() - 32.0)
    } else {
        (x, y)
    };
    let k = f.window().scale_factor();
    let Some(Ok(p)) = f.window().with_winit_window(|w| w.inner_position()) else { return };
    let _ = std::fs::write(
        std::path::PathBuf::from(std::env::var("POSTA_APP_MARKS").unwrap_or(".".into())).join("mouse"),
        format!("{} {}{right}", p.x + (x * k) as i32, p.y + (y * k) as i32),
    );
}
fn run(a: &Rc<App>, c: &str, arg: &str) {
    let f = &a.f;
    match c {
        "collega" => f.invoke_link_up(arg.into()),
        "entra" => {
            let (u, p) = arg.split_once(' ').unwrap_or(("prova", "prova"));
            f.invoke_enter(u.into(), p.into(), "".into())
        }
        // A folder of the first mailbox.
        "cartella" => {
            let c = a.p.borrow().mailboxes.first().map(|m| m.id.clone());
            a.go(crate::state::Where::of(c.as_deref(), arg))
        }
        "apri" => f.invoke_open(arg.parse().unwrap_or(0), false),
        "destro" => f.invoke_row_context(arg.parse().unwrap_or(0), 420.0, 260.0),
        "chiudi" => {
            f.set_menu_is_open(false);
            f.set_search_open(false);
            f.set_question_open(false);
            crate::more::close(a)
        }
        "domanda" => {
            f.set_question_open(false);
            f.invoke_answer(arg == "sì");
        }
        "ricerca" => {
            f.invoke_focus_search();
            f.set_search(arg.into());
            f.invoke_searching(arg.into())
        }
        "cerca" => f.invoke_search_now(arg.into()),
        "tutto" => f.invoke_close_search(),
        // The proxy: on the first page its kind, in the settings what is typed there and a try.
        "strada" => {
            f.set_way_open(arg != "0");
            f.set_way_kind(arg.parse().unwrap_or(0))
        }
        "rete" => {
            // Opening starts from nothing, so the choice comes after. Nothing is filled in: the page says what is missing.
            crate::way_settings::open(a);
            crate::sheet::set_typed("via tipo", arg);
            crate::way_settings::test(a)
        }
        "proxy" => {
            crate::way_settings::open(a);
            crate::sheet::set_typed("via tipo", "2");
            crate::sheet::set_typed("via indirizzo", arg);
            crate::way_settings::test(a)
        }
        "scambia" => f.invoke_swap_dates(),
        // What the menu of the icon next to the clock does.
        "orologio" => crate::tray::run(a, arg),
        // The mouse, really: on what the page draws, with `xdotool` in `screenshots.sh`.
        "clicca" => click(a, arg),
        // Two fingers on the touchpad, which xdotool cannot do.
        "conferma" => {
            f.set_question_open(false);
            f.invoke_answer(true)
        }
        "esportato" => crate::export::try_out(),
        "pdf" => crate::pdf::try_out(arg),
        "pizzico" => a.page.try_pinch(),
        // Away for a while the web view goes; back, it is made again.
        "nascondi" => a.hide(),
        "libera" => {
            a.page.let_go();
            a.watch_away()
        }
        "testata" => {
            a.try_header(arg);
            // Hidden, the list must leave all its room to the message; back, take it again.
            if arg == "colonne" {
                use slint::ComponentHandle;
                let f = f.as_weak();
                slint::Timer::single_shot(Duration::from_millis(600), move || {
                    if let Some(f) = f.upgrade() {
                        println!(
                            "elenco nascosto: {}, largo {}, mail larga {}",
                            f.get_list_hidden(),
                            f.get_list_w(),
                            f.get_mail_w()
                        );
                        if !f.get_can_hide() || f.get_list_hidden() != (f.get_list_w() == 0.0) {
                            eprintln!("il tasto non nasconde l'elenco");
                            std::process::exit(1)
                        }
                    }
                })
            }
        }
        // Certified mail opens on the message inside. Looked for where it wasn't, for a while nobody noticed.
        "pec" => {
            let inside = a.read.borrow().as_ref().is_some_and(|d| d["inside"] == true);
            println!("originale della PEC: {inside}");
            if !inside {
                eprintln!("la PEC non si apre sul messaggio originale");
                std::process::exit(1)
            }
        }
        // An attached message is read here, in the place of the one around it: once it was lost, and it was only downloaded.
        "allegato" => {
            let inner = a.read.borrow().as_ref().is_some_and(crate::attached::is_inner);
            println!("messaggio allegato aperto: {inner}");
            if inner != (arg == "dentro") {
                eprintln!("il messaggio allegato non si legge qui");
                std::process::exit(1)
            }
        }
        "misura" => {
            let (k, v) = arg.split_once(' ').unwrap_or((arg, ""));
            let n: u32 = v.parse().unwrap_or(0);
            a.store.change(|i| match k {
                "interfaccia" => i.interface = n,
                "righe" => i.preview_lines = n,
                "colonne" => i.two_columns = n == 2,
                _ => i.menu_below = n == 1,
            });
            a.arrange();
            a.colors();
            a.draw()
        }
        "tavolozza" => f.set_tints_open(arg != "chiudi"),
        "tinta" => f.invoke_tint_chosen(arg.parse().unwrap_or(0)),
        "tema" => a.preference("theme", arg.into()),
        "lingua" => a.preference("language", arg.into()),
        "rispondi" => f.invoke_command("rispondi".into(), 0.0, 0.0),
        "archivia" => f.invoke_command("archivia".into(), 0.0, 0.0),
        "scrivi" => crate::composer::new_message(a),
        // The message being written: "campo a ida", "testo Ciao", "componi invia".
        "campo" => {
            if let Some((k, t)) = arg.split_once(' ') {
                match k {
                    "a" => f.set_s_a(t.into()),
                    "cc" => {
                        f.set_s_more(true);
                        f.set_s_cc(t.into())
                    }
                    _ => f.set_s_subject(t.into()),
                }
                crate::composer::written(a, k, t)
            }
        }
        "contatto" => crate::composer::contact(a, arg),
        "componi" => crate::composer::tap(a, arg, 700.0, 300.0),
        "scegli" => crate::composer::pick(arg),
        // The notifications: "avvisi completa casella 5", "avviso riga", then what the server makes up at "posta-nuova".
        "avvisi" => {
            let mut w = arg.split(' ').map(String::from);
            a.store.change(|i| {
                i.notice_style = w.next().unwrap_or_default();
                if let Some(g) = w.next() {
                    i.notice_groups = g
                }
                if let Some(n) = w.next().and_then(|n| n.parse().ok()) {
                    i.notice_place = n
                }
                i.notice_waits = false;
                i.notice_seconds = 60
            });
            crate::popups::changed(a);
            crate::more::open(a, "impostazioni avvisi")
        }
        "avviso" => match arg {
            "prova" => crate::popups::try_out(a),
            "fuoco" => {
                use slint::{ComponentHandle, winit_030::WinitWindowAccessor};
                println!(
                    "fuoco dopo: {:?}, avviso {:?}",
                    f.window().with_winit_window(|w| w.has_focus()),
                    crate::popups::position()
                )
            }
            w => match crate::popups::first() {
                Some(t) => crate::popups::tap(a, &t, w),
                None => println!("nessun avviso"),
            },
        },
        "posta-nuova" => a.submit("POST", "api/prova-avviso".into(), serde_json::json!({"how": arg}), |_, _| {}),
        // Dragged borders, then the button that puts them back; the settings must be open on Appearance.
        "larghezze" => {
            a.store.change(|i| (i.menu_width, i.list_width) = (300.0, 520.0));
            a.arrange();
            crate::settings::usual_widths(a);
            let now = (f.get_menu_width(), f.get_list_width());
            println!("larghezze: {now:?}");
            if now != crate::store::WIDTHS {
                eprintln!("il tasto non rimette le larghezze");
                std::process::exit(1)
            }
        }
        // The copy for when the server is away, and the pretend server that goes away.
        "copia" => crate::collect::collect_now(a),
        "server" => {
            a.submit("POST", "api/prova-spento".into(), serde_json::json!({"off": arg == "spento"}), |_, _| {});
        }
        // The wheel, over the page of the settings.
        "scorri" => {
            use slint::{ComponentHandle, LogicalPosition, platform::WindowEvent};
            let w = f.window();
            let s = w.size().to_logical(w.scale_factor());
            w.dispatch_event(WindowEvent::PointerScrolled {
                position: LogicalPosition::new(s.width * 0.7, s.height * 0.5),
                delta_x: 0.0,
                delta_y: -arg.parse().unwrap_or(0.0),
            });
            // Pages longer than the window once stopped scrolling, and only the pictures showed it.
            let f = f.as_weak();
            slint::Timer::single_shot(std::time::Duration::from_millis(400), move || {
                if let Some(f) = f.upgrade() {
                    println!("pagina a {}", f.get_sheet_down());
                    if f.get_sheet_down() >= 0.0 {
                        eprintln!("la pagina non scorre");
                        std::process::exit(1)
                    }
                }
            })
        }
        // Opened by hand with "large" chosen: from small and hidden to the whole screen.
        "finestra" => {
            use slint::{ComponentHandle, Timer};
            a.store.change(|i| i.open_large = arg == "grande");
            if arg != "grande" {
                return;
            }
            f.window().set_maximized(false);
            Timer::single_shot(Duration::from_millis(400), || {
                crate::app::with(|a| {
                    println!("prima ingrandita: {}", a.f.window().is_maximized());
                    a.hide();
                    a.front()
                })
            });
            Timer::single_shot(Duration::from_millis(1600), || {
                crate::app::with(|a| {
                    println!("ora ingrandita: {}", a.f.window().is_maximized());
                    if !a.f.window().is_maximized() {
                        eprintln!("la finestra non si è ingrandita");
                        std::process::exit(1)
                    }
                })
            })
        }
        // The mouse still on an icon: after a moment its name shows. The names were always in the code, and for a long time nothing drew them.
        "suggerimento" => {
            use slint::{ComponentHandle, LogicalPosition, platform::WindowEvent};
            f.window().dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(f.get_leave_x(), f.get_leave_y()),
            });
            let f = f.as_weak();
            slint::Timer::single_shot(Duration::from_millis(1500), move || {
                if let Some(f) = f.upgrade() {
                    println!("suggerimento: {}", f.get_hint_shown());
                    if f.get_hint_shown() != tr!("Esci").as_str() {
                        eprintln!("l'icona non dice che cosa fa");
                        std::process::exit(1)
                    }
                }
            })
        }
        // Signing out is asked twice; saying no the second time, one stays.
        "uscita-doppia" => {
            f.invoke_footer("esci".into());
            f.set_question_open(false);
            f.invoke_answer(true);
            println!("seconda domanda: {}", f.get_question());
            if !f.get_question_open() || f.get_question() != tr!("Confermi di nuovo?").as_str() {
                eprintln!("l'uscita non chiede una seconda conferma");
                std::process::exit(1)
            }
        }
        // An address touched in another program: a second Posta starts with the link, hands it over and leaves.
        "collegamento" => {
            let started = std::env::current_exe()
                .and_then(|p| std::process::Command::new(p).arg(arg).env_remove("POSTA_APP_STEPS").spawn());
            println!("seconda Posta: {}", started.is_ok());
        }
        // The same with an .ics file.
        "file-ics" => {
            let file = std::env::temp_dir().join("concerto.ics");
            let _ = std::fs::write(&file, "BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n");
            let started = std::env::current_exe()
                .and_then(|p| std::process::Command::new(p).arg(file).env_remove("POSTA_APP_STEPS").spawn());
            println!("seconda Posta: {}", started.is_ok());
        }
        "file-aperto" => {
            let t = crate::event_file::on_screen(a);
            println!("eventi del file: {t}");
            if t != "Riunione del progetto" {
                eprintln!("il file .ics non mostra il suo evento");
                std::process::exit(1)
            }
        }
        "collegato" => {
            println!("oggetto dal collegamento: {}", f.get_s_subject());
            if !crate::composer::is_open() || f.get_s_subject() != "Prova" {
                eprintln!("il collegamento non apre un messaggio nuovo");
                std::process::exit(1)
            }
        }
        "editore" => println!("editore: {} lettere", crate::composer::try_out()),
        // Pages shorter than the window once began above it, without their heading.
        "altro" => {
            crate::more::open(a, arg);
            let f = slint::ComponentHandle::as_weak(f);
            let arg = arg.to_string();
            slint::Timer::single_shot(Duration::from_millis(1200), move || {
                if let Some(f) = f.upgrade() {
                    println!("{arg}: comincia a {}", f.get_sheet_down());
                    if f.get_sheet_open() && f.get_sheet_down().abs() > 0.5 {
                        eprintln!("la pagina {arg} non comincia dall'alto");
                        std::process::exit(1)
                    }
                }
            })
        }
        "evento" => crate::calendar::try_out(a, arg),
        "firma" => crate::signatures::try_out(a, arg),
        x => crate::more::try_out(a, x, arg),
    }
}

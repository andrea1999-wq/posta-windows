//! An .ics opened from the computer: the appointments in it, and which calendar to keep them in. As the ones attached to a
//! message (`invites.rs`), but on a page of its own and without answering: a file doesn't say which mailbox was invited.
use crate::{
    api::Outcome,
    app::{App, then},
    calendar::{sources, visible_calendars},
    event,
    events::zone,
    invites::{self, SHOWN, Todo},
    sheet::{self, Card, list, text_of},
};
use serde_json::{Value, json};
use std::{cell::RefCell, io::Read, path::Path, rc::Rc};

/// As on the server (format/received.rs).
const LARGEST: u64 = 2 * 1024 * 1024;
const PAGE: &str = "file-evento";
const CALENDAR: &str = "calendario";

/// `v`: what the server read in it; `checked`: whether the calendars were asked too; `said`: what came out of the last thing done.
#[derive(Clone, Default)]
struct Opened {
    name: String,
    content: String,
    v: Value,
    checked: bool,
    said: String,
}
thread_local!(static S: RefCell<Opened> = RefCell::default());

/// Its text; None if it's too large to be an appointment.
fn text_in(path: &Path) -> std::io::Result<Option<String>> {
    let mut b = vec![];
    std::fs::File::open(path)?.take(LARGEST + 1).read_to_end(&mut b)?;
    // Old programs don't write UTF-8: then each byte is a character, as on the server for the attached ones.
    Ok((b.len() as u64 <= LARGEST)
        .then(|| String::from_utf8(b).unwrap_or_else(|e| e.into_bytes().iter().map(|b| *b as char).collect())))
}
pub fn open(a: &Rc<App>, path: String) {
    let known = a.p.borrow().io["version"].as_str().is_none_or(|v| crate::state::has(v, (1, 38), (99, 0)));
    if !known {
        return a.say(&tr!("Per aprire i file .ics il server di Posta va aggiornato."));
    }
    a.rt.spawn_blocking(move || {
        let read = text_in(path.as_ref());
        then(move |a| {
            let content = match read {
                Ok(Some(t)) => t,
                Ok(None) => return a.say(&tr!("Questo file è troppo grande per essere un evento.")),
                Err(e) => return a.say(&tr!("Non riesco ad aprire il file: {0}", e)),
            };
            let name = Path::new(&path).file_name().unwrap_or_default().to_string_lossy().into_owned();
            S.set(Opened { name, content, ..Default::default() });
            sheet::open(a, PAGE);
            draw(a);
            ask(a, false)
        })
    });
}
/// First what the file says, then whether a calendar already has it.
fn ask(a: &Rc<App>, saved: bool) {
    let (api, content) = (a.api.clone(), S.with_borrow(|s| s.content.clone()));
    let body = json!({"content": content, "tz": zone(), "saved": saved});
    a.run(
        async move {
            let calendars = if saved { None } else { Some(api.load("api/calendars").await?) };
            Ok((calendars, api.submit("POST", "api/invite/file", body).await?))
        },
        move |a, r: Outcome<(Option<Value>, Value)>| {
            // Another file may have been opened meanwhile, or the page closed.
            if sheet::label(a) != PAGE || S.with_borrow(|s| s.content != content) {
                return;
            }
            match r {
                Ok((calendars, v)) => {
                    if let Some(l) = calendars {
                        sources(l)
                    }
                    S.with_borrow_mut(|s| {
                        s.v = v;
                        s.checked = saved
                    });
                    draw(a);
                    if !saved {
                        ask(a, true)
                    }
                }
                Err(e) => {
                    sheet::set_typed("errore", e.explain());
                    draw(a)
                }
            }
        },
    )
}
fn draw(a: &Rc<App>) {
    let o = S.with_borrow(Opened::clone);
    let l = list(&o.v["events"]);
    let mut c = Card::new(o.name).waiting(l.is_empty() && !sheet::has("errore"));
    for e in l.iter().take(SHOWN) {
        c.tab();
        c.heading(invites::title_of(e)).caption(invites::rows_of(e).join("\n"));
        if e["cancelled"] != true && e["reply"].is_null() {
            event::links(&mut c, e, true)
        }
        if !text_of(e, "description").trim().is_empty() {
            c.read_only(text_of(e, "description"));
        }
    }
    c.tab();
    if l.len() > SHOWN {
        c.caption(tr!("e altri {0}", l.len() - SHOWN));
    }
    c.mistakes();
    let left = invites::todo(&o.v);
    if !o.said.is_empty() {
        c.heading(o.said);
    } else if left == Todo::Nothing {
        c.heading(invites::already_in(&l).unwrap_or_default());
    }
    let calendars = invites::writable();
    if left == Todo::Add && calendars.is_empty() && !l.is_empty() {
        c.caption(tr!("Per creare un evento collega prima un calendario, dal menu Calendario."));
    } else if let Some(t) = invites::what_to_do(left, false).filter(|_| o.checked || left == Todo::Add) {
        if left == Todo::Add {
            let entries = calendars.iter().map(|x| (text_of(x, "id").into(), text_of(x, "name").into())).collect();
            c.chosen(tr!("Calendario"), entries, &calendar(a), |a, k| {
                sheet::set_typed(CALENDAR, k);
                draw(a)
            });
        }
        c.icon_button("tasto", "i_calendar_add", t, move |a| keep(a, left));
    }
    c.show(a, PAGE)
}
/// The one chosen here, or the one the settings say for the invitations, or the one used last.
fn calendar(a: &App) -> String {
    let there = |id: &String| visible_calendars().iter().any(|c| c["id"] == id.as_str());
    let chosen = Some(sheet::typed(CALENDAR)).filter(there);
    chosen.or_else(|| invites::target(a).filter(there)).or_else(|| event::usual_calendar(a)).unwrap_or_default()
}
fn keep(a: &Rc<App>, left: Todo) {
    // Those already in a calendar stay there: nothing to choose.
    let id = if left == Todo::Add { calendar(a) } else { String::new() };
    let content = S.with_borrow_mut(|s| {
        s.said.clear();
        s.content.clone()
    });
    let body = json!({"content": content, "tz": zone(), "calendarId": id});
    sheet::submit(a, "POST", "api/invite/file/keep".into(), body, draw, |a, r| {
        S.with_borrow_mut(|s| s.said = invites::outcome(&r));
        ask(a, true)
    })
}
/// What the page says, for the trial run.
#[cfg(debug_assertions)]
pub fn on_screen(a: &App) -> String {
    if sheet::label(a) != PAGE {
        return String::new();
    }
    S.with_borrow(|s| list(&s.v["events"]).iter().map(invites::title_of).collect::<Vec<_>>().join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_text_of_a_file() {
        let d = crate::store::test_folder("file-evento");
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("a.ics");
        for (bytes, text) in [("Città".as_bytes(), "Città"), (b"Citt\xe0", "Città")] {
            std::fs::write(&f, bytes).unwrap();
            assert_eq!(text_in(&f).unwrap().as_deref(), Some(text))
        }
        std::fs::write(&f, vec![b'a'; LARGEST as usize + 1]).unwrap();
        assert_eq!(text_in(&f).unwrap(), None);
        assert!(text_in(&d.join("b.ics")).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
}

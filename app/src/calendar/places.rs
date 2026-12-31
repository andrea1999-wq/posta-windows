//! Where an event is: the search among the places of OpenStreetMap, asked by our server, and the link to the map.
use crate::{
    api::escape,
    app::App,
    sheet::{self, Card, Entry, clear, fetched, list, put, set_typed, text_of, typed},
};
use std::rc::Rc;

/// The field of the event and what was found for it.
const FIELD: &str = "luogo";
const FOUND: &str = "luoghi";
/// Google Maps, in the browser; None: it isn't a place but a link.
pub fn map(location: &str) -> Option<String> {
    let l = location.lines().map(str::trim).filter(|r| !r.is_empty()).collect::<Vec<_>>().join(", ");
    if !worth(&l) && l.chars().count() > 2 || l.is_empty() {
        return None;
    }
    Some(format!(
        "https://www.google.com/maps/search/?api=1&query={}",
        escape(&l.chars().take(300).collect::<String>())
    ))
}
/// Not a link, and long enough to say something.
fn worth(t: &str) -> bool {
    let l = t.to_lowercase();
    t.trim().chars().count() > 2 && !l.contains("http://") && !l.contains("https://")
}

/// The field with its search; `redraw` draws the page again.
pub fn field(c: &mut Card, now: &str, search: bool, redraw: fn(&Rc<App>)) {
    if !search {
        c.field(FIELD, tr!("Luogo"), "", now);
        return;
    }
    c.field_submit(
        FIELD,
        tr!("Luogo"),
        tr!("Cerca un posto o un indirizzo, o incolla il link della riunione"),
        now,
        move |a| look(a, redraw),
    );
    match fetched(FOUND) {
        Some(x) => {
            let l = list(&x["places"]);
            if x["available"] == false {
                c.caption(tr!("La ricerca dei luoghi è spenta su questo server."));
            } else if l.is_empty() {
                c.caption(tr!("Nessun posto con queste parole: va bene anche scritto così."));
            }
            for p in &l {
                let address = text_of(p, "address").to_string();
                c.entry(Entry::of(text_of(p, "title")).hint(text_of(p, "detail")).glyph("i_place").tap(move |a| {
                    set_typed(FIELD, &address);
                    clear(FOUND);
                    redraw(a)
                }));
            }
            if !l.is_empty() {
                c.caption("© OpenStreetMap");
            }
        }
        None => {
            c.icon_button("tasto2", "i_search", tr!("Cerca il luogo"), move |a| look(a, redraw));
        }
    }
    c.icon_button("tasto2", "i_place", tr!("Apri in Google Maps"), |a| match map(&typed(FIELD)) {
        Some(u) => crate::file::outside(&u),
        None => a.say(&tr!("Scrivi prima un luogo.")),
    });
}
pub fn look(a: &Rc<App>, redraw: fn(&Rc<App>)) {
    let words = typed(FIELD).trim().to_string();
    if !worth(&words) {
        return a.say(&tr!("Scrivi almeno tre lettere."));
    }
    clear(FOUND);
    a.say(&tr!("Cerco…"));
    let (api, page) = (a.api.clone(), sheet::label(a));
    a.run(async move { api.load(&format!("api/places?q={}", escape(&words))).await }, move |a, r| {
        if sheet::label(a) != page {
            return;
        }
        match r {
            Ok(x) => {
                a.f.set_notice_open(false);
                put(FOUND, x);
                redraw(a)
            }
            Err(e) => a.mistake(&e),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn on_the_map() {
        assert_eq!(
            map("Via Roma 1\nTorino").unwrap(),
            "https://www.google.com/maps/search/?api=1&query=Via%20Roma%201%2C%20Torino"
        );
        assert_eq!((map("https://meet.example.com/x"), map(" \n "), map("  ")), (None, None, None));
        assert!(map("B2").is_some() && worth("Bar") && !worth("B2") && !worth("HTTPS://x.example"));
    }
}

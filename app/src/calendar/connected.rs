//! The connected calendars: the services, connecting one, names and colours.
use crate::{
    app::App,
    calendar::{K, open, save_agenda, sources},
    sheet::{self, Card, Entry, fetched, list, text_of, typed},
    site_sign_in, themes,
};
use serde_json::{Value, json};
use slint::Color;
use std::rc::Rc;

struct Service {
    label: String,
    variant: &'static str,
    url: Option<&'static str>,
    domains: &'static [&'static str],
    hint: String,
    site: Option<&'static str>,
}
fn services() -> Vec<Service> {
    let x =
        |label: String, variant, url, domains, hint: String| Service { label, variant, url, domains, hint, site: None };
    vec![
        Service {
            site: Some("google"),
            ..x(
                "Google".into(),
                "ics",
                None,
                &["gmail.com", "googlemail.com"],
                tr!(
                    "Sola lettura. In Google Calendar, dal computer: Impostazioni del calendario, «Integra calendario», copia l’«Indirizzo segreto in formato iCal»."
                ),
            )
        },
        x(
            "iCloud".into(),
            "caldav",
            Some("https://caldav.icloud.com/"),
            &["icloud.com", "me.com", "mac.com"],
            tr!("Serve una password specifica per le app, da creare su account.apple.com."),
        ),
        x(
            tr!("Outlook e Microsoft 365"),
            "ics",
            None,
            &["outlook.com", "outlook.it", "hotmail.com", "hotmail.it", "live.com", "live.it", "msn.com"],
            tr!(
                "Sola lettura. In Outlook sul web: Impostazioni, Calendario, «Calendari condivisi», «Pubblica un calendario», copia il collegamento ICS. L’azienda può averlo disattivato."
            ),
        ),
        x(
            "Yahoo".into(),
            "caldav",
            Some("https://caldav.calendar.yahoo.com/"),
            &["yahoo.com", "yahoo.it", "yahoo.de", "ymail.com"],
            tr!("Serve una password per le app."),
        ),
        x(
            "Infomaniak".into(),
            "caldav",
            Some("https://sync.infomaniak.com/"),
            &["ik.me", "ikmail.com", "etik.com"],
            tr!("Il nome utente e la password per le app sono nella pagina «Sincronizza» del calendario Infomaniak."),
        ),
        x(
            "Nextcloud".into(),
            "caldav",
            None,
            &[],
            tr!("Scrivi l’indirizzo del tuo Nextcloud; serve una password per le app, da Impostazioni, Sicurezza."),
        ),
        x(
            "Fastmail".into(),
            "caldav",
            Some("https://caldav.fastmail.com/dav/calendars"),
            &["fastmail.com", "fastmail.fm"],
            tr!("Serve una password per le app."),
        ),
        x(
            "GMX".into(),
            "caldav",
            Some("https://caldav.gmx.net/begenda/dav/users/"),
            &["gmx.de", "gmx.net", "gmx.at", "gmx.ch"],
            String::new(),
        ),
        x("WEB.DE".into(), "caldav", Some("https://caldav.web.de/begenda/dav/users/"), &["web.de"], String::new()),
        x("Posteo".into(), "caldav", Some("https://posteo.de:8443/"), &["posteo.de", "posteo.net"], String::new()),
        x("Aruba".into(), "caldav", Some("https://syncdav.aruba.it/"), &[], String::new()),
        x("AOL".into(), "caldav", Some("https://caldav.aol.com/"), &["aol.com"], String::new()),
        x(tr!("Altro CalDAV"), "caldav", None, &[], String::new()),
        x(tr!("Indirizzo iCal (.ics)"), "ics", None, &[], tr!("Sola lettura: festività, turni, calendari pubblicati.")),
    ]
}
pub fn handle(a: &Rc<App>) {
    sheet::open(a, "calendari");
    if K.with_borrow(|k| k.sources.iter().flatten().next().is_none()) { choose_service(a) } else { linked_sources(a) }
}
fn place(f: &Value) -> String {
    let mut l = if f["kind"] == "google" {
        vec![text_of(f, "user").to_string()]
    } else {
        vec![text_of(f, "host").to_string(), text_of(f, "user").to_string()]
    };
    if f["kind"] == "ics" {
        l.push(tr!("sola lettura"))
    }
    l.retain(|x| !x.is_empty());
    l.join(" · ")
}
fn linked_sources(a: &Rc<App>) {
    let mut c = Card::new(tr!("Calendari")).back(open);
    c.mistakes();
    for f in K.with_borrow(|k| k.sources.clone()).unwrap_or_default() {
        let id = text_of(&f, "id").to_string();
        c.tab();
        c.entry(Entry::of(text_of(&f, "name")).hint(place(&f)).with(
            "i_refresh",
            tr!("Cerca calendari nuovi"),
            move |a| {
                sheet::submit(
                    a,
                    "POST",
                    format!("api/calendar-sources/{}/refresh", crate::api::escape(&id)),
                    Value::Null,
                    linked_sources,
                    |_, v| sources(v),
                )
            },
        ));
        for x in list(&f["calendars"]) {
            let k = format!("nome {}", text_of(&x, "id"));
            let y = x.clone();
            c.field_submit(&k, "", tr!("Nome"), text_of(&x, "name"), {
                let k = k.clone();
                move |a| {
                    let mut y = y.clone();
                    y["name"] = typed(&k).trim().into();
                    if !text_of(&y, "name").is_empty() {
                        save_agenda(a, &y, linked_sources)
                    }
                }
            });
            let tints: Vec<Color> = themes::TINTS.iter().map(|t| themes::rgb(t.1)).collect();
            let now = themes::TINTS.iter().position(|t| themes::rgb(t.1) == themes::from_text(text_of(&x, "color")));
            c.tints(tints, now, move |a, n| {
                let mut y = x.clone();
                y["color"] = format!("#{:06x}", themes::TINTS[n].1).into();
                save_agenda(a, &y, linked_sources)
            });
        }
        let (id, label) = (text_of(&f, "id").to_string(), text_of(&f, "name").to_string());
        c.icon_button("rosso", "", tr!("Scollega"), move |a| {
            let id = id.clone();
            a.ask(
                &tr!("Scollega"),
                &tr!("Scollegare {0}? Gli eventi restano dove sono, qui non si vedranno più.", label),
                &tr!("Scollega"),
                true,
                move |a| {
                    sheet::submit(
                        a,
                        "DELETE",
                        format!("api/calendar-sources/{}", crate::api::escape(&id)),
                        Value::Null,
                        linked_sources,
                        |_, v| sources(v),
                    )
                },
            )
        });
    }
    c.tab();
    c.caption(tr!("Gli eventi restano sul loro servizio: Posta li legge al momento."));
    c.footer_button("tasto", "i_plus", tr!("Collega un calendario"), choose_service);
    c.show(a, "calendari");
}
fn choose_service(a: &Rc<App>) {
    let placeholder = K.with_borrow(|k| k.sources.iter().flatten().next().is_none());
    let mut c =
        Card::new(tr!("Collega un calendario")).back(move |a| if placeholder { open(a) } else { linked_sources(a) });
    c.tab();
    for (i, x) in services().into_iter().enumerate() {
        c.entry(Entry::of(x.label).glyph(if x.site.is_some() { "i_google" } else { "i_calendar" }).tap(move |a| {
            sheet::open(a, "servizio");
            sheet::put("quale", i.into());
            service(a)
        }));
    }
    c.show(a, "calendari/servizi");
}
fn service(a: &Rc<App>) {
    let x = services().swap_remove(fetched("quale").and_then(|q| q.as_u64()).unwrap_or(0) as usize);
    let mut c = Card::new(&x.label).back(|a| {
        sheet::open(a, "calendari");
        choose_service(a)
    });
    c.tab();
    let sign_ins: Vec<String> =
        list(&a.p.borrow().io["oauth"]).iter().filter_map(|x| x.as_str().map(Into::into)).collect();
    if let Some(who) = x.site
        && sign_ins.iter().any(|y| y == who)
        && !sheet::has("a mano")
    {
        site_sign_in::push(
            &mut c,
            who,
            site_sign_in::What::Calendars,
            json!({"email": "", "displayName": "", "color": ""}),
            service,
            |a, notice| {
                if let Some(t) = notice {
                    a.say(&t)
                }
                sheet::open(a, "calendari");
                let api = a.api.clone();
                a.run(async move { api.load("api/calendars").await }, |a, r| {
                    if let Ok(v) = r {
                        sources(v)
                    }
                    if sheet::is_open("calendari") {
                        linked_sources(a)
                    }
                });
                linked_sources(a)
            },
        );
        c.icon_button("tasto2", "", tr!("Usa l’indirizzo segreto iCal, in sola lettura"), |a| {
            sheet::set_typed("a mano", "1");
            service(a)
        });
        return c.show(a, "servizio");
    }
    c.caption(&x.hint);
    if x.site.is_some() && sign_ins.is_empty() {
        c.caption(tr!("Così vedi soltanto gli appuntamenti. Per modificarli serve l’accesso con Google: lo accende chi gestisce questo server, da Impostazioni, Accessi."));
    }
    if x.url.is_none() {
        c.field(
            "url",
            if x.variant == "ics" { tr!("Indirizzo del calendario") } else { tr!("Indirizzo del server") },
            if x.variant == "ics" { "https://…/basic.ics" } else { "https://cloud.example.com" },
            "",
        );
        if x.variant == "ics" {
            c.caption(tr!("Chi ha questo indirizzo legge il calendario: Posta lo tiene cifrato e non lo mostra più."));
        }
    }
    if x.variant == "caldav" {
        let likely =
            a.p.borrow()
                .mailboxes
                .iter()
                .find(|c| c.email.rsplit('@').next().is_some_and(|d| x.domains.contains(&d.to_lowercase().as_str())))
                .map(|c| c.email.clone())
                .unwrap_or_default();
        c.field("utente", tr!("Nome utente"), "", &likely).secret("parola", "Password", "");
    }
    c.field("nome", tr!("Nome (facoltativo)"), &x.label, "").mistakes();
    c.footer_button("tasto", "", if sheet::busy() { tr!("Mi collego…") } else { tr!("Collega") }, move |a| {
        let ics = x.variant == "ics";
        let label = typed("nome").trim().to_string();
        let j = json!({
            "kind": x.variant,
            "name": if label.is_empty() { x.label.clone() } else { label },
            "url": x.url.map_or_else(|| typed("url").trim().to_string(), Into::into),
            "user": if ics { String::new() } else { typed("utente").trim().into() },
            "password": if ics { String::new() } else { typed("parola") },
        });
        sheet::submit(a, "POST", "api/calendar-sources".into(), j, service, |a, v| {
            sources(v);
            sheet::open(a, "calendari");
            linked_sources(a)
        });
    });
    c.show(a, "servizio");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn i_services() {
        for x in services() {
            assert!(x.variant == "ics" || x.variant == "caldav");
            if let Some(u) = x.url {
                assert!(u.starts_with("https://") && x.variant == "caldav", "{}", x.label)
            }
        }
        assert_eq!(
            (
                place(&json!({"kind": "ics", "host": "example.com", "user": ""})),
                place(&json!({"kind": "google", "host": "x", "user": "a@b.c"}))
            ),
            ("example.com · sola lettura".into(), "a@b.c".into())
        );
    }
}

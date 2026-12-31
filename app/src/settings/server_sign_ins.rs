//! Google's and Microsoft's sign-ins, set once by the server's manager. As ServerSignIns.tsx.
use crate::{
    C,
    app::App,
    settings::sign_ins,
    sheet::{self, Card, Entry, clear, fetched, list, put, set_typed, text_of, typed},
    site_sign_in,
};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

pub fn ask_sign_ins(a: &Rc<App>) {
    sheet::ask(a, "api/server/oauth", "accessi", sign_ins);
    sheet::ask(a, "api/calendars", "calendari", sign_ins);
    sheet::ask(a, "api/drives/check", "drive", sign_ins)
}
pub fn id_microsoft(t: &str) -> bool {
    let p: Vec<&str> = t.trim().split('-').collect();
    p.iter().map(|x| x.len()).eq([8, 4, 4, 4, 12]) && p.iter().all(|x| x.bytes().all(|b| b.is_ascii_hexdigit()))
}
/// The JSON file of a "Web application" client, exactly as Google gives it.
pub fn read_google(caption: &str, way_back: &str) -> Result<(String, String), String> {
    let w = serde_json::from_str::<Value>(caption).unwrap_or_default()["web"].clone();
    if text_of(&w, "client_id").is_empty() || text_of(&w, "client_secret").is_empty() {
        return Err(tr!("Non è il file giusto: serve il JSON di un client «Applicazione web», con il segreto."));
    }
    if !list(&w["redirect_uris"]).iter().any(|u| u == way_back) {
        return Err(tr!(
            "In questo client manca l'URI di reindirizzamento {0}: aggiungilo su Google e scarica di nuovo il file.",
            way_back
        ));
    }
    Ok((text_of(&w, "client_id").into(), text_of(&w, "client_secret").into()))
}
/// Google's client IDs start with the project number: the links open the right project, not the last one used.
pub fn api_google(which: &str, client: &str) -> String {
    let p = client
        .split('-')
        .next()
        .filter(|p| client.contains('-') && !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    format!(
        "https://console.cloud.google.com/apis/library/{which}.googleapis.com{}",
        p.map(|p| format!("?project={p}")).unwrap_or_default()
    )
}
pub fn changed(a: &Rc<App>, l: Value) {
    put("accessi", l);
    for k in ["aperto", "client", "segreto"] {
        clear(k)
    }
    let api = a.api.clone();
    a.run(async move { api.load("api/me").await }, |a, r| {
        if let Ok(v) = r {
            a.p.borrow_mut().io = v
        }
        if sheet::is_open("impostazioni/accessi") {
            sign_ins(a)
        }
    });
    ask_sign_ins(a)
}
pub fn sign_in_cards(a: &Rc<App>, c: &mut Card) {
    let k = a.f.global::<C>();
    c.error(typed("errore accessi"));
    c.mistakes();
    for x in list(&fetched("accessi").unwrap_or_default()) {
        let who: &'static str = if x["provider"] == "google" { "google" } else { "microsoft" };
        let google = who == "google";
        let client = text_of(&x, "clientId").to_string();
        let lit = !client.is_empty();
        let calendar_missing =
            google && lit && fetched("calendari").is_some_and(|l| !list(&l).iter().any(|f| f["kind"] == "google"));
        let drive = fetched("drive").map(|d| text_of(&d, "google").to_string()).unwrap_or_default();
        let drive_missing = google && lit && (drive == "off" || drive == "missing");
        let (status, tint) = if calendar_missing {
            (tr!("Acceso, manca il calendario"), k.get_notification())
        } else if drive_missing {
            (tr!("Acceso, manca Google Drive"), k.get_notification())
        } else if lit {
            (tr!("Acceso"), k.get_success())
        } else {
            (tr!("Da configurare"), k.get_notification())
        };
        c.tab();
        c.entry(
            Entry::of(if google {
                tr!("Google (Gmail e calendari)")
            } else {
                tr!("Microsoft (Outlook, Hotmail, 365)")
            })
            .glyph(if google { "i_google" } else { "i_microsoft" })
            .hint(status)
            .tint(tint),
        );
        let opens = |c: &mut Card, t: String, u: String| {
            c.entry(Entry::of(t).glyph("i_link").tap(move |_| crate::file::outside(&u)));
        };
        if calendar_missing {
            c.caption(tr!(
                "L’accesso per la posta è a posto, ma per vedere e modificare gli appuntamenti servono altri tre passi:"
            ));
            for (q, n) in [("calendar-json", "Google Calendar API"), ("caldav", "CalDAV API")] {
                opens(c, tr!("Apri {0} e premi «Abilita».", n), api_google(q, &client))
            }
            c.caption(tr!("Aspetta un paio di minuti, poi collega Google da Calendario, «Gestisci i calendari»: scegli il tuo account e lascia tutte le spunte."));
        }
        if drive_missing {
            c.caption(tr!("Serve per mandare con un link i file troppo grandi per una mail:"));
            opens(c, tr!("Apri {0} e premi «Abilita».", "Google Drive API"), api_google("drive", &client));
            if drive == "off" {
                c.caption(tr!("Aspetta un paio di minuti, poi premi «Ricontrolla».")).icon_button(
                    "tasto2",
                    "i_refresh",
                    tr!("Ricontrolla"),
                    |a| sheet::ask(a, "api/drives/check", "drive", sign_ins),
                );
            } else {
                site_sign_in::push(
                    c,
                    "google",
                    site_sign_in::What::File,
                    json!({"email": "", "displayName": "", "color": ""}),
                    sign_ins,
                    |a, t| {
                        if let Some(t) = t {
                            a.say(&t)
                        }
                        ask_sign_ins(a)
                    },
                );
            }
        }
        if lit {
            if x["fixed"] == true {
                c.caption(tr!("Deciso dalla configurazione del server."));
            } else {
                c.icon_button("rosso", "", tr!("Spegni"), move |a| {
                    a.ask(
                        &tr!("Spegni"),
                        &tr!(
                            "Spegnere l'accesso con {0}? Per riaccenderlo servono di nuovo i dati dell'app.",
                            site_sign_in::label(who)
                        ),
                        &tr!("Spegni"),
                        true,
                        move |a| {
                            sheet::submit(
                                a,
                                "DELETE",
                                format!("api/server/oauth/{who}"),
                                Value::Null,
                                sign_ins,
                                changed,
                            )
                        },
                    )
                });
            }
            continue;
        }
        c.caption(if google {
            tr!("Senza, le caselle Gmail si collegano solo con una password per le app, e i calendari di Google solo in lettura.")
        } else {
            tr!("Senza, le caselle Outlook, Hotmail e Microsoft 365 non si possono collegare: Microsoft non accetta più le password.")
        });
        if typed("aperto") != who {
            c.icon_button("tasto2", "", tr!("Configura"), move |a| {
                for k in ["client", "segreto", "errore"] {
                    clear(k)
                }
                set_typed("aperto", who);
                sign_ins(a)
            });
            continue;
        }
        let way_back = text_of(&x, "redirect").to_string();
        if google {
            opens(
                c,
                "1. ".to_string()
                    + &tr!(
                        "Apri {0}, crea un progetto e premi «Inizia». Nome: Posta. Email: la tua. Pubblico: Esterno.",
                        "Google Auth Platform"
                    ),
                "https://console.cloud.google.com/auth/overview".into(),
            );
            c.caption("2. ".to_string() + &tr!("In «Branding», senza logo, metti nell'ordine la pagina iniziale, la privacy e i termini qui sotto. Come dominio autorizzato va il tuo, senza la parte prima (example.com)."));
            let base = way_back.split("/auth/").next().unwrap_or("").to_string();
            for p in ["informazioni", "privacy", "condizioni"] {
                c.copy(format!("{base}/{p}"));
            }
            c.caption("3. ".to_string() + &tr!("In «Pubblico» premi «Pubblica app»: finché resta in prova, Google scollega le caselle ogni 7 giorni."));
            c.caption(
                "4. ".to_string()
                    + &tr!("In «Client» crea un client di tipo «Applicazione web» con questo URI di reindirizzamento:"),
            )
            .copy(&way_back);
            c.caption("5. ".to_string() + &tr!("Scarica subito il file JSON, perché Google mostra il segreto una volta sola, e caricalo qui sotto. Poi cancellalo dal dispositivo."));
            for (q, n) in
                [("calendar-json", "Google Calendar API"), ("caldav", "CalDAV API"), ("drive", "Google Drive API")]
            {
                opens(c, tr!("Apri {0} e premi «Abilita».", n), api_google(q, ""))
            }
            {
                let r = way_back.clone();
                c.icon_button("tasto2", "i_text", tr!("Carica il file JSON"), move |a| {
                    let r = r.clone();
                    a.run(
                        async move {
                            Ok(match rfd::AsyncFileDialog::new().add_filter("JSON", &["json"]).pick_file().await {
                                Some(f) => Some(f.read().await),
                                None => None,
                            })
                        },
                        move |a, b| {
                            if let Ok(Some(b)) = b {
                                match read_google(&String::from_utf8_lossy(&b), &r) {
                                    Ok((i, t)) => {
                                        set_typed("client", i);
                                        set_typed("segreto", t);
                                        clear("errore")
                                    }
                                    Err(e) => set_typed("errore", e),
                                }
                                sign_ins(a)
                            }
                        },
                    )
                });
            }
            c.field("client", tr!("ID client"), "", "").secret("segreto", tr!("Segreto del client"), "");
        } else {
            opens(
                c,
                "1. ".to_string() + &tr!("Apri {0} e premi «Nuova registrazione».", tr!("Entra, Registrazioni app")),
                "https://entra.microsoft.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade".into(),
            );
            c.caption("2. ".to_string() + &tr!("Compila il modulo così, poi premi «Registra»:"));
            for (n, x) in [
                (tr!("Nome"), "Posta".into()),
                (tr!("Tipi di account supportati"), tr!("Qualsiasi tenant Entra ID + account Microsoft personali")),
                (
                    tr!("URI di reindirizzamento, la tendina"),
                    tr!("Client pubblico/nativo (per dispositivi mobili e desktop)"),
                ),
            ] {
                c.caption(format!("{n}: {x}"));
            }
            c.caption(tr!("URI di reindirizzamento, l'indirizzo")).copy(&way_back);
            c.caption("3. ".to_string() + &tr!("Nella pagina che si apre copia «ID applicazione (client)» e incollalo qui sotto. Non servono né un segreto né le «Autorizzazioni API»: Posta le chiede quando colleghi la casella."));
            c.field("client", tr!("ID applicazione"), "00000000-0000-0000-0000-000000000000", "");
        }
        c.icon_button("tasto", "", tr!("Accendi"), move |a| {
            let (i, t) = (typed("client").trim().to_string(), typed("segreto").trim().to_string());
            if if google { i.is_empty() || t.is_empty() } else { !id_microsoft(&i) } {
                return a.say(&tr!("Manca qualcosa: ricontrolla i campi."));
            }
            sheet::submit(
                a,
                "PUT",
                format!("api/server/oauth/{who}"),
                json!({"clientId": i, "secret": if google { t } else { String::new() }}),
                sign_ins,
                changed,
            );
        });
        c.icon_button("tasto2", "", tr!("Annulla"), |a| {
            clear("aperto");
            sign_ins(a)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn server_sign_ins() {
        assert!(
            id_microsoft(" 12345678-1234-ABCD-1234-1234567890ab ")
                && !id_microsoft("12345678-1234-1234-1234-1234567890ag")
                && !id_microsoft("")
        );
        let r = "https://posta.example.com/auth/google/callback";
        let j = |u: &str| json!({"web": {"client_id": "12-x", "client_secret": "s", "redirect_uris": [u]}}).to_string();
        assert_eq!(read_google(&j(r), r), Ok(("12-x".into(), "s".into())));
        assert!(
            read_google(&j("https://altro.example"), r).is_err()
                && read_google("{\"installed\":{}}", r).is_err()
                && read_google("boh", r).is_err()
        );
        assert!(
            api_google("drive", "12-x").ends_with("?project=12")
                && api_google("drive", "").ends_with(".com")
                && api_google("drive", "ab-c").ends_with(".com")
        );
    }
}

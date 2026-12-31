//! The settings in a file, and back: what a move to another server needs besides the mail. As SettingsFile.tsx on the site.
use crate::{
    app::App,
    more::number,
    sheet::{self, Card, clear, int_of, list, set_typed, typed},
};
use serde_json::Value;
use std::rc::Rc;

fn here() -> bool {
    sheet::is_open("impostazioni/trasferimenti")
}
fn redraw(a: &Rc<App>) {
    if here() {
        crate::transfer::draw(a)
    }
}
pub fn draw(a: &App, c: &mut Card) {
    if !crate::waiting::supported(a) {
        return;
    }
    c.tab();
    c.heading(tr!("Le impostazioni"));
    c.icon_button("tasto", "i_download", tr!("Scarica le impostazioni"), save).icon_button(
        "tasto2",
        "i_attachment",
        tr!("Riprendi da un file"),
        choose,
    );
    c.caption(typed("impostazioni riprese"));
    c.caption(tr!("Firme, regole, categorie, risposte pronte, risposta automatica e preferenze; per chi gestisce il server anche ciò che ha deciso per tutti. Nessuna password: su un altro server collega prima le stesse caselle."));
}
fn save(a: &Rc<App>) {
    let api = a.api.clone();
    a.run(
        async move {
            let d = api.load("api/settings/export").await?;
            let Some(f) = rfd::AsyncFileDialog::new()
                .set_file_name("posta-impostazioni.json")
                .add_filter("JSON", &["json"])
                .save_file()
                .await
            else {
                return Ok(None);
            };
            let to = f.path().to_path_buf();
            Ok(Some((
                std::fs::write(&to, serde_json::to_vec_pretty(&d).unwrap_or_default()).map_err(|e| e.to_string()),
                to,
            )))
        },
        |a, r| match r {
            Ok(Some((Ok(()), to))) => {
                let d = to.parent().map(|p| p.to_path_buf()).unwrap_or_default();
                a.notify(
                    &tr!("Salvato: {0}", to.file_name().unwrap_or_default().to_string_lossy()),
                    Some((tr!("Apri la cartella"), Box::new(move |_| crate::file::open(&d)))),
                )
            }
            Ok(Some((Err(e), _))) => a.say(&e),
            Ok(None) => {}
            Err(e) => a.mistake(&e),
        },
    );
}
fn choose(a: &Rc<App>) {
    a.run(
        async {
            Ok(match rfd::AsyncFileDialog::new().add_filter("JSON", &["json"]).pick_file().await {
                Some(f) => Some(serde_json::from_slice::<Value>(&f.read().await).ok().filter(Value::is_object)),
                None => None,
            })
        },
        |a, r| match r {
            Ok(Some(Some(d))) => a.ask(
                &tr!("Riprendere le impostazioni da questo file?"),
                &tr!("Aspetto, notifiche e le altre preferenze diventano quelle del file. Firme, regole e risposte pronte si aggiungono a quelle che hai."),
                &tr!("Riprendi"),
                false,
                move |a| {
                    clear("impostazioni riprese");
                    sheet::submit(a, "POST", "api/settings/import".into(), d, redraw, |a, v| {
                        set_typed("impostazioni riprese", imported(&v));
                        a.renew_all()
                    })
                },
            ),
            Ok(Some(None)) => a.say(&tr!("Questo file non contiene le impostazioni di Posta")),
            _ => {}
        },
    );
}
/// What came in, and which mailboxes it named that aren't here.
fn imported(r: &Value) -> String {
    let mut l = vec![];
    if r["preferences"] == true {
        l.push(tr!("preferenze"))
    }
    if r["away"] == true {
        l.push(tr!("risposta automatica"))
    }
    for (k, name) in [
        ("signatures", tr!("firme")),
        ("replies", tr!("risposte pronte")),
        ("rules", tr!("regole")),
        ("topics", tr!("categorie")),
        ("senders", tr!("scelte sui mittenti")),
        ("office", tr!("voci decise per tutti")),
    ] {
        if int_of(r, k) > 0 {
            l.push(format!("{name} {}", number(int_of(r, k))))
        }
    }
    let said = if l.is_empty() {
        tr!("Non c’era niente di nuovo da aggiungere.")
    } else {
        tr!("Riprese: {0}.", l.join(", "))
    };
    let lacking: Vec<String> = list(&r["missing"]).iter().filter_map(|x| x.as_str().map(Into::into)).collect();
    if lacking.is_empty() {
        said
    } else {
        format!(
            "{said} {}",
            tr!(
                "Qui non ci sono le caselle {0}: collegale e riprendi il file, così firme e scelte tornano al loro posto.",
                lacking.join(", ")
            )
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn what_came_in() {
        assert_eq!(imported(&json!({"signatures": 0, "missing": []})), "Non c’era niente di nuovo da aggiungere.");
        let t = imported(&json!({
            "preferences": true,
            "away": false,
            "signatures": 2,
            "rules": 1200,
            "missing": ["anna@example.com"],
        }));
        assert!(t.starts_with("Riprese: preferenze, firme 2, regole 1.200. ") && t.contains("anna@example.com"), "{t}");
    }
}

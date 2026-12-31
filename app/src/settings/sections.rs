//! The sections of the settings: the same names, order and colours as the web page (`SECTIONS` in sections.tsx) and the
//! Android app. "Questo computer" is only here, and "avvisi" is what the others call "notifiche".
use crate::SectionTab;
use slint::Color;

pub struct Section {
    pub id: &'static str,
    pub glyph: &'static str,
    pub hue: u32,
    /** A gap in the menu before it. */
    pub gap: bool,
}
const fn one(id: &'static str, glyph: &'static str, hue: u32, gap: bool) -> Section {
    Section { id, glyph, hue, gap }
}
pub const ALL: [Section; 15] = [
    one("aspetto", "i_palette", 0x8b5cf6, false),
    one("elenco", "i_list", 0x2563eb, false),
    one("lettura", "i_read", 0x0e7f9c, true),
    one("scrittura", "i_write", 0xc2570c, false),
    one("firme", "i_signature", 0x7e22ce, false),
    one("risposte", "i_ready", 0x4d7c0f, false),
    one("filtri", "i_filter", 0x15803d, false),
    one("avvisi", "i_bell", 0xdc2626, true),
    one("calendario", "i_calendar", 0x0f766e, false),
    one("computer", "i_computer", 0x475569, false),
    one("sicurezza", "i_shield", 0x4f46e5, false),
    one("trasferimenti", "i_download", 0x0369a1, false),
    one("assistenti", "i_assistant", 0xbe185d, true),
    one("utenti", "i_people", 0xa21caf, false),
    one("accessi", "i_key", 0xa16207, false),
];
pub fn label(k: &str) -> String {
    match k {
        "aspetto" => tr!("Aspetto"),
        "elenco" => tr!("Elenco"),
        "lettura" => tr!("Lettura"),
        "scrittura" => tr!("Scrittura"),
        "firme" => tr!("Firme"),
        "risposte" => tr!("Risposte§pronte"),
        "filtri" => tr!("Filtri"),
        "avvisi" => tr!("Notifiche"),
        "calendario" => tr!("Calendario"),
        "computer" => tr!("Questo computer"),
        "sicurezza" => tr!("Sicurezza"),
        "trasferimenti" => tr!("Esporta e importa"),
        "assistenti" => tr!("Assistenti"),
        "utenti" => tr!("Utenti"),
        _ => tr!("Accessi e aggiornamenti"),
    }
}
pub fn about(k: &str) -> String {
    match k {
        "aspetto" => tr!("Tema, colore, dimensioni e lingua"),
        "elenco" => tr!("Come si vedono i messaggi e il menu"),
        "lettura" => tr!("Immagini, pixel e allegati di ciò che ricevi"),
        "scrittura" => tr!("Invio, pixel di lettura e file grandi"),
        "firme" => tr!("Con foto, colori e icone, per tutte le caselle o per una"),
        "risposte" => tr!("Testi pronti, e la risposta automatica quando sei via"),
        "filtri" => tr!("Gruppi, categorie, contrassegni e spam"),
        "avvisi" => tr!("Quando avvisarti della posta e che cosa mostrare"),
        "calendario" => tr!("Notifiche degli appuntamenti, promemoria e inviti"),
        "computer" => tr!("Avvio, server e uscita"),
        "sicurezza" => tr!("Password, verifica in due passaggi e passkey"),
        "trasferimenti" => tr!("La posta di una casella e le impostazioni in un file, e viceversa"),
        "assistenti" => tr!("Chi può usare la tua posta al posto tuo"),
        "utenti" => tr!("Chi usa questo server, chi lo gestisce e quanto può usare"),
        _ => tr!("Versione dell'app, Google e Microsoft"),
    }
}
/// What only some have: who runs the server, and what that server can do.
#[derive(Default)]
pub struct Has {
    pub manager: bool,
    pub users: bool,
    pub alerts: bool,
    pub signatures: bool,
    pub transfers: bool,
    pub answers: bool,
}
pub fn shown(k: &str, h: &Has) -> bool {
    match k {
        "utenti" => h.manager && h.users,
        "calendario" => h.alerts,
        "firme" => h.signatures,
        "trasferimenti" => h.transfers,
        "risposte" => h.answers,
        _ => true,
    }
}
/// "posta" was the name of a section up to 1.16.
pub fn find(k: &str) -> &'static Section {
    ALL.iter().find(|x| x.id == k).unwrap_or(&ALL[if k == "posta" { 2 } else { 0 }])
}
/// Which way the page moves: 1 it comes in from the right, -1 from the left, 0 still.
pub fn way(from: &str, to: &str) -> i32 {
    let at = |k: &str| ALL.iter().position(|x| x.id == k);
    match (at(from), at(to)) {
        (Some(a), Some(b)) => (b as i32 - a as i32).signum(),
        _ => 0,
    }
}
pub fn tab(x: &Section) -> SectionTab {
    SectionTab {
        id: x.id.into(),
        glyph: x.glyph.into(),
        caption: label(x.id).into(),
        hint: about(x.id).into(),
        tint: Color::from_argb_encoded(0xff00_0000 | x.hue),
        gap: x.gap,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_and_colours() {
        for x in &ALL {
            assert!(!label(x.id).is_empty() && !about(x.id).is_empty());
            assert_eq!(ALL.iter().filter(|y| y.hue == x.hue).count(), 1, "{}", x.id)
        }
        assert_eq!((find("filtri").id, find("posta").id, find("").id), ("filtri", "lettura", "aspetto"));
    }
    #[test]
    fn who_sees_what() {
        let all = || Has { manager: true, users: true, alerts: true, signatures: true, transfers: true, answers: true };
        assert!(ALL.iter().all(|x| shown(x.id, &all())) && shown("accessi", &Has::default()));
        assert!(
            !shown("utenti", &Has { users: false, ..all() })
                && !shown("utenti", &Has { manager: false, ..all() })
                && !shown("calendario", &Has { alerts: false, ..all() })
                && !shown("firme", &Has { signatures: false, ..all() })
                && !shown("trasferimenti", &Has { transfers: false, ..all() })
                && !shown("risposte", &Has { answers: false, ..all() })
        );
    }
    #[test]
    fn towards_the_chosen_one() {
        assert_eq!(
            (way("aspetto", "filtri"), way("accessi", "elenco"), way("filtri", "filtri"), way("", "elenco")),
            (1, -1, 0, 0)
        )
    }
}

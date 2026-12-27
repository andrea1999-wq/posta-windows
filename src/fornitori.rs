//! Mail services with their servers ready: the same as FORNITORI in web/src/accountForm.ts.
use serde_json::{Value, json};

pub type Server = (&'static str, u16, &'static str);
#[derive(Clone, Default)]
pub struct Fornitore { pub id: &'static str, pub nome: String, pub domini: &'static [&'static str], pub imap: Option<Server>, pub smtp: Option<Server>, /** Saving a copy in Sent: not if the service already does. */ pub copia: bool, /** Among the first; the others are further down. */ pub primo: bool, /** The user name is only the part before the @. */ pub senza_dominio: bool, pub per_app: bool, pub sito: Option<&'static str>, pub nota: String, pub link: Option<&'static str>, /** With mail programs it can't work: why. */ pub chiuso: String }
const YAHOO: &[&str] = &["yahoo.com", "yahoo.it", "yahoo.de", "yahoo.fr", "yahoo.es", "yahoo.co.uk", "ymail.com", "rocketmail.com", "myyahoo.com", "yahoo.at", "yahoo.be", "yahoo.ca", "yahoo.cz", "yahoo.dk", "yahoo.fi", "yahoo.gr", "yahoo.hu", "yahoo.ie", "yahoo.in", "yahoo.nl", "yahoo.no", "yahoo.pl", "yahoo.pt", "yahoo.ro", "yahoo.se", "yahoo.co.id", "yahoo.co.in", "yahoo.co.nz", "yahoo.co.th", "yahoo.co.za", "yahoo.com.ar", "yahoo.com.au", "yahoo.com.br", "yahoo.com.hk", "yahoo.com.mx", "yahoo.com.ph", "yahoo.com.sg", "yahoo.com.tr", "yahoo.com.tw", "yahoo.com.vn"];
fn f(id: &'static str, nome: impl Into<String>, domini: &'static [&'static str], imap: Server, smtp: Server) -> Fornitore { Fornitore { id, nome: nome.into(), domini, imap: Some(imap), smtp: Some(smtp), copia: true, ..Default::default() } }
const T: &str = "tls"; const S: &str = "starttls";
/// `accessi`: the sites one can sign in from with this server. Without them the password is left, if there is one.
pub fn tutti(accessi: &[String]) -> Vec<Fornitore> {
    let app = tr!("Serve una password per le app.");
    let imap = tr!("Prima va acceso l’accesso IMAP nelle impostazioni della casella, sul sito.");
    let l = vec![
        Fornitore { copia: false, primo: true, per_app: true, sito: Some("google"), nota: tr!("Serve una “password per le app”, con la verifica in due passaggi di Google attiva. Quella normale non funziona."), link: Some("https://myaccount.google.com/apppasswords"), ..f("gmail", "Gmail", &["gmail.com", "googlemail.com"], ("imap.gmail.com", 993, T), ("smtp.gmail.com", 465, T)) },
        Fornitore { id: "outlook", nome: tr!("Outlook e Hotmail"), domini: &["outlook.com", "outlook.it", "outlook.de", "outlook.fr", "outlook.es", "hotmail.com", "hotmail.it", "hotmail.de", "hotmail.fr", "hotmail.es", "hotmail.co.uk", "live.com", "live.it", "live.de", "live.fr", "msn.com"], primo: true, sito: Some("microsoft"), ..Default::default() },
        Fornitore { id: "m365", nome: "Microsoft 365".into(), primo: true, sito: Some("microsoft"), ..Default::default() },
        Fornitore { primo: true, per_app: true, nota: tr!("Serve una password specifica per le app."), link: Some("https://account.apple.com"), ..f("icloud", "iCloud", &["icloud.com", "me.com", "mac.com"], ("imap.mail.me.com", 993, T), ("smtp.mail.me.com", 587, S)) },
        Fornitore { primo: true, per_app: true, nota: app, link: Some("https://login.yahoo.com/account/security"), ..f("yahoo", "Yahoo", YAHOO, ("imap.mail.yahoo.com", 993, T), ("smtp.mail.yahoo.com", 465, T)) },
        Fornitore { primo: true, nota: tr!("Con la verifica in due passaggi attiva serve una password specifica per le app."), ..f("libero", "Libero", &["libero.it", "iol.it", "inwind.it", "blu.it"], ("imapmail.libero.it", 993, T), ("smtp.libero.it", 465, T)) },
        Fornitore { primo: true, nota: tr!("Per le caselle dei domini Aruba. La PEC ha un altro server: è nell’elenco."), ..f("aruba", "Aruba", &[], ("imaps.aruba.it", 993, T), ("smtps.aruba.it", 465, T)) },
        Fornitore { primo: true, ..f("infomaniak", "Infomaniak", &["ik.me", "ikmail.com", "etik.com"], ("mail.infomaniak.com", 993, T), ("mail.infomaniak.com", 465, T)) },
        Fornitore { primo: true, nota: imap.clone(), ..f("gmx", "GMX", &["gmx.de", "gmx.net", "gmx.at", "gmx.ch", "gmx.eu", "gmx.org", "gmx.info"], ("imap.gmx.net", 993, T), ("mail.gmx.net", 465, T)) },
        Fornitore { primo: true, senza_dominio: true, nota: imap.clone(), ..f("webde", "WEB.DE", &["web.de"], ("imap.web.de", 993, T), ("smtp.web.de", 465, T)) },
        Fornitore { primo: true, nota: tr!("Per le caselle dei domini OVH (MX Plan). Email Pro ed Exchange hanno un altro server: scrivilo a mano."), ..f("ovh", "OVH", &[], ("ssl0.ovh.net", 993, T), ("ssl0.ovh.net", 465, T)) },
        f("alice", "Alice", &["alice.it"], ("in.alice.it", 143, S), ("out.alice.it", 587, S)),
        Fornitore { per_app: true, nota: tr!("Serve una password per le app, dalla pagina di sicurezza di AOL."), ..f("aol", "AOL", &["aol.com", "aol.de", "aol.it"], ("imap.aol.com", 993, T), ("smtp.aol.com", 465, T)) },
        f("arubapec", "Aruba PEC", &["pec.it", "arubapec.it"], ("imaps.pec.aruba.it", 993, T), ("smtps.pec.aruba.it", 465, T)),
        Fornitore { per_app: true, nota: tr!("Serve una password per le app, da “Privacy & Security”."), ..f("fastmail", "Fastmail", &["fastmail.com", "fastmail.fm"], ("imap.fastmail.com", 993, T), ("smtp.fastmail.com", 465, T)) },
        f("freenet", "Freenet", &["freenet.de"], ("mx.freenet.de", 993, T), ("mx.freenet.de", 465, T)),
        f("ionos", tr!("IONOS (Italia)"), &[], ("imap.ionos.it", 993, T), ("smtp.ionos.it", 465, T)),
        f("ionosde", tr!("IONOS (Germania)"), &[], ("imap.ionos.de", 993, T), ("smtp.ionos.de", 465, T)),
        f("mailbox", "mailbox.org", &["mailbox.org"], ("imap.mailbox.org", 993, T), ("smtp.mailbox.org", 465, T)),
        f("posteo", "Posteo", &["posteo.de", "posteo.net", "posteo.eu"], ("posteo.de", 993, T), ("posteo.de", 465, T)),
        Fornitore { id: "proton", nome: "Proton Mail".into(), domini: &["proton.me", "protonmail.com", "pm.me"], chiuso: tr!("Proton non lascia entrare i programmi di posta: serve il suo Bridge, che gira solo sul computer. Da un server come Posta non si può collegare."), ..Default::default() },
        f("strato", "Strato", &[], ("imap.strato.de", 993, T), ("smtp.strato.de", 465, T)),
        Fornitore { nota: tr!("Serve la “Passwort für E-Mail-Programme”, diversa da quella del sito."), ..f("tonline", "T-Online", &["t-online.de", "magenta.de"], ("secureimap.t-online.de", 993, T), ("securesmtp.t-online.de", 465, T)) },
        f("tim", "TIM", &["tim.it"], ("imap.tim.it", 143, S), ("smtp.tim.it", 587, S)),
        f("tiscali", "Tiscali", &["tiscali.it"], ("imap.tiscali.it", 993, T), ("smtp.tiscali.it", 465, T)),
        f("virgilio", "Virgilio", &["virgilio.it"], ("in.virgilio.it", 993, T), ("out.virgilio.it", 465, T)),
        Fornitore { copia: false, nota: imap.clone(), ..f("zoho", tr!("Zoho (Europa)"), &["zohomail.eu"], ("imap.zoho.eu", 993, T), ("smtp.zoho.eu", 465, T)) },
        Fornitore { copia: false, nota: imap, ..f("zohocom", tr!("Zoho (Stati Uniti)"), &["zohomail.com", "zoho.com"], ("imap.zoho.com", 993, T), ("smtp.zoho.com", 465, T)) },
    ];
    l.into_iter().map(|x| match x.sito { Some(s) if !accessi.iter().any(|a| a == s) => { let chiuso = if x.imap.is_some() { x.chiuso.clone() } else { tr!("{0} fa entrare solo dal sito di {1}, e su questo server non è ancora possibile.", x.nome, crate::dal_sito::nome(s)) }; Fornitore { sito: None, chiuso, ..x } } _ => x }).collect()
}
pub fn di<'a>(l: &'a [Fornitore], email: &str) -> Option<&'a Fornitore> { let d = email.split_once('@')?.1.trim().to_lowercase(); l.iter().find(|f| f.domini.contains(&d.as_str())) }
/// The service using this server: recognised behind one's own domain too.
pub fn del_server<'a>(l: &'a [Fornitore], host: &str) -> Option<&'a Fornitore> {
    let h = host.to_lowercase();
    if ["outlook.com", "office365.com", "office.com", "hotmail.com", "live.com"].iter().any(|d| h == *d || h.ends_with(&format!(".{d}"))) { return l.iter().find(|f| f.id == "m365") }
    l.iter().find(|f| f.imap.is_some_and(|i| i.0 == h))
}
pub fn porta(imap: bool, tls: &str) -> u16 { match (imap, tls) { (true, "tls") => 993, (true, _) => 143, (_, "tls") => 465, (_, "starttls") => 587, _ => 25 } }
/// Puts the servers in the form, keeping what is already written.
pub fn con_server(m: &mut Value, imap: &Value, smtp: &Value, copia: bool) {
    // A password written for another service must not end up with this one.
    let prima = m["imap"]["host"].as_str().unwrap_or("").to_string();
    let via = !prima.is_empty() && imap["host"] != prima.as_str();
    let email = m["email"].clone();
    for (k, x) in [("imap", imap), ("smtp", smtp)] {
        for c in ["host", "port", "tls"] { m[k][c] = x[c].clone() }
        m[k]["user"] = if x["user"].is_string() { x["user"].clone() } else { email.clone() };
        if via { m[k]["password"] = "".into() }
    }
    m["appendSent"] = copia.into();
}
pub fn con_fornitore(m: &mut Value, f: &Fornitore) {
    let (Some(i), Some(o)) = (f.imap, f.smtp) else { return };
    let e = m["email"].as_str().unwrap_or("");
    let u = if f.senza_dominio { e.split('@').next().unwrap_or("").to_string() } else { e.to_string() };
    let j = |x: Server| json!({"host": x.0, "port": x.1, "tls": x.2, "user": u});
    con_server(m, &j(i), &j(o), f.copia);
}
pub fn indirizzo_intero(s: &str) -> bool { crate::destinatari::valido(s) && s.split_once('@').is_some_and(|(_, d)| d.rsplit_once('.').is_some_and(|(a, b)| !a.is_empty() && b.len() >= 2)) }

#[cfg(test)]
mod prove {
    use super::*;
    fn m() -> Value { json!({"email": "ada@web.de", "imap": {"host": "", "password": ""}, "smtp": {"host": "", "password": ""}}) }
    #[test]
    fn riconosciuti() {
        let l = tutti(&["google".into()]);
        assert_eq!((di(&l, "a@Gmail.com").unwrap().id, di(&l, "a@yahoo.co.uk").unwrap().id), ("gmail", "yahoo"));
        assert!(di(&l, "a@example.com").is_none() && del_server(&l, "outlook.office365.com").unwrap().id == "m365" && del_server(&l, "imap.gmx.net").unwrap().id == "gmx" && del_server(&l, "nonlive.com").is_none());
        // Google signs in from its site, Microsoft isn't set up here.
        let x = |id: &str| l.iter().find(|f| f.id == id).unwrap();
        assert!(x("gmail").sito == Some("google") && x("outlook").sito.is_none() && !x("outlook").chiuso.is_empty() && tutti(&[])[0].chiuso.is_empty());
        for f in &l { assert_eq!(f.imap.is_some(), f.smtp.is_some(), "{}", f.id) }
    }
    #[test]
    fn nel_modulo() {
        let l = tutti(&[]); let mut v = m();
        con_fornitore(&mut v, l.iter().find(|f| f.id == "webde").unwrap());
        assert_eq!((v["imap"]["user"].as_str(), v["smtp"]["port"].as_u64(), &v["appendSent"]), (Some("ada"), Some(465), &json!(true)));
        v["imap"]["password"] = "segreta".into();
        con_fornitore(&mut v, l.iter().find(|f| f.id == "webde").unwrap()); assert_eq!(v["imap"]["password"], "segreta");
        con_fornitore(&mut v, l.iter().find(|f| f.id == "gmx").unwrap()); assert_eq!(v["imap"]["password"], "");
        assert_eq!((porta(true, "tls"), porta(false, "starttls"), porta(false, "none")), (993, 587, 25));
        assert!(indirizzo_intero("a@b.it") && !indirizzo_intero("a@b") && !indirizzo_intero("a@.it") && !indirizzo_intero("a b@c.it"));
    }
}

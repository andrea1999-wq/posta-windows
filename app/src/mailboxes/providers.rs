//! Mail services with their servers ready: the same as FORNITORI in web/src/mailboxes/accountForm.ts.
use serde_json::{Value, json};

pub type Server = (&'static str, u16, &'static str);
#[derive(Clone, Default)]
pub struct Provider {
    pub id: &'static str,
    pub label: String,
    pub domains: &'static [&'static str],
    pub imap: Option<Server>,
    pub smtp: Option<Server>,
    /** Saving a copy in Sent: not if the service already does. */
    pub copy: bool,
    /** Among the first; the others are further down. */
    pub first: bool,
    /** The user name is only the part before the @. */
    pub without_domain: bool,
    pub for_app: bool,
    pub site: Option<&'static str>,
    pub hint: String,
    pub link: Option<&'static str>,
    /** With mail programs it can't work: why. */
    pub closed: String,
}
const YAHOO: &[&str] = &[
    "yahoo.com",
    "yahoo.it",
    "yahoo.de",
    "yahoo.fr",
    "yahoo.es",
    "yahoo.co.uk",
    "ymail.com",
    "rocketmail.com",
    "myyahoo.com",
    "yahoo.at",
    "yahoo.be",
    "yahoo.ca",
    "yahoo.cz",
    "yahoo.dk",
    "yahoo.fi",
    "yahoo.gr",
    "yahoo.hu",
    "yahoo.ie",
    "yahoo.in",
    "yahoo.nl",
    "yahoo.no",
    "yahoo.pl",
    "yahoo.pt",
    "yahoo.ro",
    "yahoo.se",
    "yahoo.co.id",
    "yahoo.co.in",
    "yahoo.co.nz",
    "yahoo.co.th",
    "yahoo.co.za",
    "yahoo.com.ar",
    "yahoo.com.au",
    "yahoo.com.br",
    "yahoo.com.hk",
    "yahoo.com.mx",
    "yahoo.com.ph",
    "yahoo.com.sg",
    "yahoo.com.tr",
    "yahoo.com.tw",
    "yahoo.com.vn",
];
fn provider(
    id: &'static str,
    label: impl Into<String>,
    domains: &'static [&'static str],
    imap: Server,
    smtp: Server,
) -> Provider {
    Provider { id, label: label.into(), domains, imap: Some(imap), smtp: Some(smtp), copy: true, ..Default::default() }
}
const T: &str = "tls";
const S: &str = "starttls";
/// `sign_ins`: the sites one can sign in from with this server. Without them the password is left, if there is one.
pub fn all(sign_ins: &[String]) -> Vec<Provider> {
    let app = tr!("Serve una password per le app.");
    let imap = tr!("Prima va acceso l’accesso IMAP nelle impostazioni della casella, sul sito.");
    let poste = tr!(
        "Serve la “password per client”, non quella del sito: si crea nella dashboard della PEC, in “Password per accesso da client”. Dopo 90 giorni va rifatta."
    );
    let l = vec![
        Provider {
            copy: false,
            first: true,
            for_app: true,
            site: Some("google"),
            hint: tr!(
                "Serve una “password per le app”, con la verifica in due passaggi di Google attiva. Quella normale non funziona."
            ),
            link: Some("https://myaccount.google.com/apppasswords"),
            ..provider(
                "gmail",
                "Gmail",
                &["gmail.com", "googlemail.com"],
                ("imap.gmail.com", 993, T),
                ("smtp.gmail.com", 465, T),
            )
        },
        Provider {
            id: "outlook",
            label: tr!("Outlook e Hotmail"),
            domains: &[
                "outlook.com",
                "outlook.it",
                "outlook.de",
                "outlook.fr",
                "outlook.es",
                "hotmail.com",
                "hotmail.it",
                "hotmail.de",
                "hotmail.fr",
                "hotmail.es",
                "hotmail.co.uk",
                "live.com",
                "live.it",
                "live.de",
                "live.fr",
                "msn.com",
            ],
            first: true,
            site: Some("microsoft"),
            ..Default::default()
        },
        Provider {
            id: "m365",
            label: "Microsoft 365".into(),
            first: true,
            site: Some("microsoft"),
            ..Default::default()
        },
        Provider {
            first: true,
            for_app: true,
            hint: tr!("Serve una password specifica per le app."),
            link: Some("https://account.apple.com"),
            ..provider(
                "icloud",
                "iCloud",
                &["icloud.com", "me.com", "mac.com"],
                ("imap.mail.me.com", 993, T),
                ("smtp.mail.me.com", 587, S),
            )
        },
        Provider {
            first: true,
            for_app: true,
            hint: app,
            link: Some("https://login.yahoo.com/account/security"),
            ..provider("yahoo", "Yahoo", YAHOO, ("imap.mail.yahoo.com", 993, T), ("smtp.mail.yahoo.com", 465, T))
        },
        Provider {
            first: true,
            hint: tr!("Con la verifica in due passaggi attiva serve una password specifica per le app."),
            ..provider(
                "libero",
                "Libero",
                &["libero.it", "iol.it", "inwind.it", "blu.it"],
                ("imapmail.libero.it", 993, T),
                ("smtp.libero.it", 465, T),
            )
        },
        Provider {
            first: true,
            hint: tr!("Per le caselle dei domini Aruba. La PEC ha un altro server: è nell’elenco."),
            ..provider("aruba", "Aruba", &[], ("imaps.aruba.it", 993, T), ("smtps.aruba.it", 465, T))
        },
        Provider {
            first: true,
            ..provider(
                "infomaniak",
                "Infomaniak",
                &["ik.me", "ikmail.com", "etik.com"],
                ("mail.infomaniak.com", 993, T),
                ("mail.infomaniak.com", 465, T),
            )
        },
        Provider {
            first: true,
            hint: imap.clone(),
            ..provider(
                "gmx",
                "GMX",
                &["gmx.de", "gmx.net", "gmx.at", "gmx.ch", "gmx.eu", "gmx.org", "gmx.info"],
                ("imap.gmx.net", 993, T),
                ("mail.gmx.net", 465, T),
            )
        },
        Provider {
            first: true,
            without_domain: true,
            hint: imap.clone(),
            ..provider("webde", "WEB.DE", &["web.de"], ("imap.web.de", 993, T), ("smtp.web.de", 465, T))
        },
        Provider {
            first: true,
            hint: tr!(
                "Per le caselle dei domini OVH (MX Plan). Email Pro ed Exchange hanno un altro server: scrivilo a mano."
            ),
            ..provider("ovh", "OVH", &[], ("ssl0.ovh.net", 993, T), ("ssl0.ovh.net", 465, T))
        },
        provider("alice", "Alice", &["alice.it"], ("in.alice.it", 143, S), ("out.alice.it", 587, S)),
        Provider {
            for_app: true,
            hint: tr!("Serve una password per le app, dalla pagina di sicurezza di AOL."),
            ..provider(
                "aol",
                "AOL",
                &["aol.com", "aol.de", "aol.it"],
                ("imap.aol.com", 993, T),
                ("smtp.aol.com", 465, T),
            )
        },
        provider(
            "arubapec",
            "Aruba PEC",
            &["pec.it", "arubapec.it"],
            ("imaps.pec.aruba.it", 993, T),
            ("smtps.pec.aruba.it", 465, T),
        ),
        Provider {
            for_app: true,
            hint: tr!("Serve una password per le app, da “Privacy & Security”."),
            ..provider(
                "fastmail",
                "Fastmail",
                &["fastmail.com", "fastmail.fm"],
                ("imap.fastmail.com", 993, T),
                ("smtp.fastmail.com", 465, T),
            )
        },
        provider("freenet", "Freenet", &["freenet.de"], ("mx.freenet.de", 993, T), ("mx.freenet.de", 465, T)),
        provider("ionos", tr!("IONOS (Italia)"), &[], ("imap.ionos.it", 993, T), ("smtp.ionos.it", 465, T)),
        provider("ionosde", tr!("IONOS (Germania)"), &[], ("imap.ionos.de", 993, T), ("smtp.ionos.de", 465, T)),
        provider(
            "mailbox",
            "mailbox.org",
            &["mailbox.org"],
            ("imap.mailbox.org", 993, T),
            ("smtp.mailbox.org", 465, T),
        ),
        Provider {
            hint: poste.clone(),
            ..provider(
                "postecert",
                "Poste PEC (postecert.it)",
                &["postecert.it", "ecp.postecert.it", "postemail.postecert.it", "pcert.postecert.it"],
                ("mail.postecert.it", 993, T),
                ("mail.postecert.it", 465, T),
            )
        },
        Provider {
            hint: poste,
            ..provider(
                "postecertifica",
                "Poste PEC (postecertifica.it)",
                &["postecertifica.it"],
                ("mail.postecertifica.it", 993, T),
                ("mail.postecertifica.it", 465, T),
            )
        },
        provider(
            "posteo",
            "Posteo",
            &["posteo.de", "posteo.net", "posteo.eu"],
            ("posteo.de", 993, T),
            ("posteo.de", 465, T),
        ),
        provider("strato", "Strato", &[], ("imap.strato.de", 993, T), ("smtp.strato.de", 465, T)),
        Provider {
            hint: tr!("Serve la “Passwort für E-Mail-Programme”, diversa da quella del sito."),
            ..provider(
                "tonline",
                "T-Online",
                &["t-online.de", "magenta.de"],
                ("secureimap.t-online.de", 993, T),
                ("securesmtp.t-online.de", 465, T),
            )
        },
        provider("tim", "TIM", &["tim.it"], ("imap.tim.it", 143, S), ("smtp.tim.it", 587, S)),
        provider("tiscali", "Tiscali", &["tiscali.it"], ("imap.tiscali.it", 993, T), ("smtp.tiscali.it", 465, T)),
        provider("virgilio", "Virgilio", &["virgilio.it"], ("in.virgilio.it", 993, T), ("out.virgilio.it", 465, T)),
        Provider {
            copy: false,
            hint: imap.clone(),
            ..provider(
                "zoho",
                tr!("Zoho (Europa)"),
                &["zohomail.eu"],
                ("imap.zoho.eu", 993, T),
                ("smtp.zoho.eu", 465, T),
            )
        },
        Provider {
            copy: false,
            hint: imap,
            ..provider(
                "zohocom",
                tr!("Zoho (Stati Uniti)"),
                &["zohomail.com", "zoho.com"],
                ("imap.zoho.com", 993, T),
                ("smtp.zoho.com", 465, T),
            )
        },
    ];
    l.into_iter()
        .map(|x| match x.site {
            Some(s) if !sign_ins.iter().any(|a| a == s) => {
                let closed = if x.imap.is_some() {
                    x.closed.clone()
                } else {
                    tr!(
                        "{0} fa entrare solo dal sito di {1}, e su questo server non è ancora possibile.",
                        x.label,
                        crate::site_sign_in::label(s)
                    )
                };
                Provider { site: None, closed, ..x }
            }
            _ => x,
        })
        .collect()
}
pub fn of_address<'a>(l: &'a [Provider], email: &str) -> Option<&'a Provider> {
    let d = email.split_once('@')?.1.trim().to_lowercase();
    l.iter().find(|f| f.domains.contains(&d.as_str()))
}
/// The service using this server: recognised behind one's own domain too.
pub fn of_server<'a>(l: &'a [Provider], host: &str) -> Option<&'a Provider> {
    let h = host.to_lowercase();
    if ["outlook.com", "office365.com", "office.com", "hotmail.com", "live.com"]
        .iter()
        .any(|d| h == *d || h.ends_with(&format!(".{d}")))
    {
        return l.iter().find(|f| f.id == "m365");
    }
    l.iter().find(|f| f.imap.is_some_and(|i| i.0 == h))
}
pub fn port(imap: bool, tls: &str) -> u16 {
    match (imap, tls) {
        (true, "tls") => 993,
        (true, _) => 143,
        (_, "tls") => 465,
        (_, "starttls") => 587,
        _ => 25,
    }
}
/// Puts the servers in the form, keeping what is already written.
pub fn with_server(m: &mut Value, imap: &Value, smtp: &Value, copy: bool) {
    // A password written for another service must not end up with this one.
    let before = m["imap"]["host"].as_str().unwrap_or("").to_string();
    let moved = !before.is_empty() && imap["host"] != before.as_str();
    let email = m["email"].clone();
    for (k, x) in [("imap", imap), ("smtp", smtp)] {
        for c in ["host", "port", "tls"] {
            m[k][c] = x[c].clone()
        }
        m[k]["user"] = if x["user"].is_string() { x["user"].clone() } else { email.clone() };
        if moved {
            m[k]["password"] = "".into()
        }
    }
    m["appendSent"] = copy.into();
}
pub fn with_provider(m: &mut Value, f: &Provider) {
    let (Some(i), Some(o)) = (f.imap, f.smtp) else { return };
    let e = m["email"].as_str().unwrap_or("");
    let u = if f.without_domain { e.split('@').next().unwrap_or("").to_string() } else { e.to_string() };
    let j = |x: Server| json!({"host": x.0, "port": x.1, "tls": x.2, "user": u});
    with_server(m, &j(i), &j(o), f.copy);
}
pub fn full_address(s: &str) -> bool {
    crate::recipients::is_valid(s)
        && s.split_once('@')
            .is_some_and(|(_, d)| d.rsplit_once('.').is_some_and(|(a, b)| !a.is_empty() && b.len() >= 2))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn m() -> Value {
        json!({"email": "ada@web.de", "imap": {"host": "", "password": ""}, "smtp": {"host": "", "password": ""}})
    }
    #[test]
    fn recognised() {
        let l = all(&["google".into()]);
        assert_eq!(
            (of_address(&l, "a@Gmail.com").unwrap().id, of_address(&l, "a@yahoo.co.uk").unwrap().id),
            ("gmail", "yahoo")
        );
        assert!(
            of_address(&l, "a@example.com").is_none()
                && of_server(&l, "outlook.office365.com").unwrap().id == "m365"
                && of_server(&l, "imap.gmx.net").unwrap().id == "gmx"
                && of_server(&l, "nonlive.com").is_none()
        );
        for d in ["postecert.it", "postecertifica.it"] {
            let f = of_address(&l, &format!("a@{d}")).unwrap();
            assert_eq!(f.imap.unwrap(), (format!("mail.{d}").as_str(), 993, T));
            assert!(f.smtp.unwrap().1 == 465 && !f.hint.is_empty());
        }
        // Google signs in from its site, Microsoft isn't set up here.
        let x = |id: &str| l.iter().find(|f| f.id == id).unwrap();
        assert!(
            x("gmail").site == Some("google")
                && x("outlook").site.is_none()
                && !x("outlook").closed.is_empty()
                && all(&[])[0].closed.is_empty()
        );
        for f in &l {
            assert_eq!(f.imap.is_some(), f.smtp.is_some(), "{}", f.id)
        }
    }
    #[test]
    fn in_form() {
        let l = all(&[]);
        let mut v = m();
        with_provider(&mut v, l.iter().find(|f| f.id == "webde").unwrap());
        assert_eq!(
            (v["imap"]["user"].as_str(), v["smtp"]["port"].as_u64(), &v["appendSent"]),
            (Some("ada"), Some(465), &json!(true))
        );
        v["imap"]["password"] = "segreta".into();
        with_provider(&mut v, l.iter().find(|f| f.id == "webde").unwrap());
        assert_eq!(v["imap"]["password"], "segreta");
        with_provider(&mut v, l.iter().find(|f| f.id == "gmx").unwrap());
        assert_eq!(v["imap"]["password"], "");
        assert_eq!((port(true, "tls"), port(false, "starttls"), port(false, "none")), (993, 587, 25));
        assert!(full_address("a@b.it") && !full_address("a@b") && !full_address("a@.it") && !full_address("a b@c.it"));
    }
}

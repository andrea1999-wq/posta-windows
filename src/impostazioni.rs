//! The settings. Those of Posta live on the server and apply everywhere; those under "Questo computer" stay here.
use crate::{aggiorna, app::App, avvio, avvisi, blocco, dal_sito, foglio::{self, Carta, Voce, c_e, dato, lista, metti, n, s, scrivi, togli, v}, sicurezza as sic, stato, temi, vassoio};
use serde_json::{Value, json};
use slint::Color;
use std::rc::Rc;

/// The last one is the server manager's only.
const SCHEDE: [&str; 7] = ["aspetto", "posta", "avvisi", "computer", "sicurezza", "assistenti", "accessi"];
fn nome(k: &str) -> String { match k { "aspetto" => tr!("Aspetto"), "posta" => tr!("Posta"), "avvisi" => tr!("Notifiche"), "computer" => tr!("Questo computer"), "sicurezza" => tr!("Sicurezza"), "assistenti" => tr!("Assistenti"), _ => tr!("Accessi") } }
pub fn apri(a: &Rc<App>, quale: &str) {
    let k = SCHEDE.iter().find(|k| **k == quale).copied().unwrap_or("aspetto");
    foglio::apri(a, &format!("impostazioni/{k}"));
    match k {
        "aspetto" => aspetto(a), "avvisi" => di_avvisi(a), "computer" => computer(a),
        "posta" => { posta(a); for (via, k) in [("api/spam", "spam"), ("api/topics", "argomenti"), ("api/star-rules", "regole"), ("api/drives", "dischi"), ("api/pixel-allowed", "permessi"), ("api/image-domains", "domini")] { foglio::chiedi(a, via, k, posta) } }
        "sicurezza" => { sicurezza(a); sic::chiedi(a) }
        "assistenti" => { assistenti(a); sic::chiedi_assistenti(a) }
        _ => { accessi(a); sic::chiedi_accessi(a) }
    }
}
fn pref(a: &App, k: &str) -> Value { a.p.borrow().preferenza(k).clone() }
fn carta(a: &App, k: &'static str) -> Carta {
    let gestore = a.p.borrow().io["manager"] == true;
    let l: Vec<&str> = SCHEDE.into_iter().filter(|k| *k != "accessi" || gestore).collect();
    let mut c = Carta::nuova(tr!("Impostazioni"));
    c.scheda(); c.schede(l.iter().map(|k| nome(k)).collect(), l.iter().position(|x| *x == k).unwrap_or(0), move |a, i| if let Some(k) = l.get(i) { apri(a, k) });
    c
}
fn mostra(c: Carta, a: &Rc<App>, k: &str) { c.mostra(a, &format!("impostazioni/{k}")) }
/// A setting of Posta, on or off; an older server may not have it.
fn si(a: &App, c: &mut Carta, t: String, nota: String, k: &'static str, ridisegna: fn(&Rc<App>)) { let x = pref(a, k); if !x.is_null() { c.si(t, nota, x == true, move |a, si| a.preferenza_poi(k, si.into(), ridisegna)); } }
fn fra(a: &App, c: &mut Carta, t: String, k: &'static str, voci: Vec<(Value, String)>, ridisegna: fn(&Rc<App>)) {
    let chiave = |v: &Value| v.as_str().map_or_else(|| v.to_string(), Into::into);
    let l = voci.iter().map(|(v, n)| (chiave(v), n.clone())).collect();
    c.scelta(t, l, &chiave(&pref(a, k)), move |a, scelta| if let Some((v, _)) = voci.iter().find(|x| chiave(&x.0) == scelta) { a.preferenza_poi(k, v.clone(), ridisegna) });
}

fn aspetto(a: &Rc<App>) {
    let mut c = carta(a, "aspetto");
    c.scheda();
    fra(a, &mut c, tr!("Tema"), "theme", std::iter::once("system").chain(temi::TEMI.iter().map(|t| t.id)).map(|id| (id.into(), temi::nome(id))).collect(), aspetto);
    c.titolo(tr!("Colore"));
    let ora = pref(a, "accent");
    c.tinte(temi::TINTE.iter().map(|t| temi::rgb(t.1)).collect::<Vec<Color>>(), temi::TINTE.iter().position(|t| ora == t.0), |a, n| a.preferenza_poi("accent", temi::TINTE[n].0.into(), aspetto));
    fra(a, &mut c, tr!("Lingua"), "language", vec![(Value::Null, tr!("Come il dispositivo")), ("it".into(), "Italiano".into()), ("en".into(), "English".into()), ("de".into(), "Deutsch".into())], aspetto);
    c.scelta(tr!("Dimensione del testo delle mail"), [80, 90, 100, 110, 120, 130].iter().map(|x| (x.to_string(), format!("{x}%"))).collect(), &a.dati.leggi().scala.to_string(), |a, k| { let x = k.parse().unwrap_or(100); a.dati.cambia(|i| i.scala = x); a.colori(); aspetto(a) });
    c.scheda();
    si(a, &mut c, tr!("Posta smart"), tr!("Divide la posta nuova in Persone, Notifiche e Newsletter. Il gruppo di un mittente si corregge dal messaggio aperto."), "smartInbox", aspetto);
    si(a, &mut c, tr!("Foto dei mittenti"), tr!("Il server le cerca su Gravatar, Libravatar o sul sito del mittente: quei servizi vedono di chi si chiede la foto, mai il tuo indirizzo IP. Spenta, si vedono le iniziali."), "contactPhotos", aspetto);
    fra(a, &mut c, tr!("Messaggi per pagina"), "pageSize", [25, 50, 100].iter().map(|n| ((*n).into(), n.to_string())).collect(), aspetto);
    mostra(c, a, "aspetto");
}

// ---- mail ----

fn attesa(n: i64) -> String { match n { 0 => tr!("Non aspettare: parte subito"), 60 => tr!("1 minuto"), n if n < 60 => tr!("{0} secondi", n), n => tr!("{0} minuti", n / 60) } }
fn posti() -> Vec<(String, String)> { vec![("any".into(), tr!("Oggetto o testo")), ("subject".into(), tr!("Oggetto")), ("text".into(), tr!("Testo")), ("from".into(), tr!("Mittente"))] }
/// "Oggetto: fattura e Mittente: @example.com".
fn descrivi(r: &Value) -> String {
    let p = posti();
    lista(&r["conditions"]).iter().map(|c| format!("{}: “{}”", p.iter().find(|x| x.0 == s(c, "in")).map_or("", |x| x.1.as_str()), s(c, "words"))).collect::<Vec<_>>().join(&if r["all"] == true { tr!(" e ") } else { tr!(" oppure ") })
}
fn regola(dove: &str, parole: &str) -> Value { json!({"all": true, "conditions": [{"in": dove, "words": parole.trim()}]}) }
fn posta(a: &Rc<App>) {
    let mut c = carta(a, "posta");
    c.sbagli(); c.scheda();
    si(a, &mut c, tr!("Segna come letti i messaggi aperti"), String::new(), "markReadOnOpen", posta);
    let ora = pref(a, "undoSendSeconds").as_i64().unwrap_or(10);
    let mut l = vec![0, 5, 10, 20, 30, 40, 50, 60, 120, 300, 600, ora]; l.sort(); l.dedup();
    fra(a, &mut c, tr!("Dopo “Invia” aspetta"), "undoSendSeconds", l.into_iter().map(|n| (n.into(), attesa(n))).collect(), posta);
    c.testo(tr!("Finché non parte puoi fermare il messaggio con “Annulla” o da “In uscita”. Parte anche se chiudi Posta."));
    si(a, &mut c, tr!("“Invia” chiede del pixel di lettura"), tr!("Se è spento il messaggio parte subito, senza pixel. Per metterlo c’è l’occhio in basso, accanto ad “Allega file”."), "askTracking", posta);
    c.scheda();
    si(a, &mut c, tr!("Mostra sempre le immagini"), tr!("Le immagini esterne si vedono appena apri un messaggio, senza chiedere. Restano bloccate nello spam, nel cestino e quando il mittente sembra falso."), "alwaysShowImages", posta);
    si(a, &mut c, tr!("Blocca i pixel di tracciamento degli altri"), tr!("Le immagini invisibili di Amazon, Google, Mailchimp e simili non si scaricano mai, nemmeno quando mostri le immagini."), "blockTrackers", posta);
    if pref(a, "blockTrackers") == true { elenco_da_togliere(&mut c, tr!("Possono sapere quando apri i loro messaggi"), "permessi", "api/pixel-allowed"); }
    if pref(a, "alwaysShowImages") != true {
        c.scheda(); c.titolo(tr!("Mostra sempre le immagini di"));
        let l = lista(&dato("domini").unwrap_or_default());
        if l.is_empty() && dato("domini").is_some() { c.testo(tr!("Nessuno: le immagini restano bloccate finché non le chiedi tu.")); }
        for d in &l { let (t, k) = (s(d, "display").to_string(), s(d, "domain").to_string()); c.voce(Voce::di(&t).con("i_chiudi", tr!("Togli {0}", t), move |a| foglio::manda(a, "DELETE", format!("api/image-domains/{}", crate::api::q(&k)), Value::Null, posta, |_, v| metti("domini", v)))); }
        let aggiungi = |a: &Rc<App>| { let d = v("dominio").trim().to_string(); if !d.is_empty() { foglio::manda(a, "POST", "api/image-domains".into(), json!({"domain": d}), posta, |_, v| { metti("domini", v); togli("dominio") }) } };
        c.campo_invio("dominio", "", "example.com", "", aggiungi).tasto("tasto2", "i_piu", tr!("Aggiungi"), aggiungi).testo(tr!("Vale anche per i sottodomini, mai per i messaggi che falliscono il controllo del mittente (DMARC)."));
    }
    spam(a, &mut c); argomenti(&mut c); stelle(&mut c); dischi(&mut c); firme(a, &mut c);
    mostra(c, a, "posta");
}
fn elenco_da_togliere(c: &mut Carta, titolo: String, k: &'static str, via: &'static str) {
    let l = lista(&dato(k).unwrap_or_default());
    if l.is_empty() { return }
    c.scheda(); c.titolo(titolo);
    for x in l { let t = x.as_str().unwrap_or("").to_string(); c.voce(Voce::di(&t).con("i_chiudi", tr!("Togli {0}", t), move |a| foglio::manda(a, "DELETE", format!("{via}/{}", crate::api::q(&t)), Value::Null, posta, move |_, v| metti(k, v)))); }
}
fn spam(a: &App, c: &mut Carta) {
    if pref(a, "spamFilter").is_null() { return }
    c.scheda();
    si(a, c, tr!("Avvisami se un messaggio sembra spam"), tr!("Impara da ciò che segni con “È spam” e “Non è spam”. Il messaggio resta in arrivo: decidi tu."), "spamFilter", posta);
    let Some(j) = dato("spam").filter(|_| pref(a, "spamFilter") == true) else { return };
    c.testo(std::iter::once(tr!("Messaggi imparati: {0} di spam, {1} buoni. Per riconoscere le parole ne servono almeno 10 e 10.", n(&j, "spam"), n(&j, "ham"))).chain(lista(&j["errors"]).iter().map(|e| s(e, "error").to_string())).collect::<Vec<_>>().join(" "));
    c.tasto("tasto2", "", if foglio::occupata() { tr!("Un momento…") } else { tr!("Impara dalla posta che ho già") }, |a| foglio::manda(a, "POST", "api/spam/learn".into(), Value::Null, posta, |a, v| { metti("spam", v); a.rinfresca() }));
    if n(&j, "spam") + n(&j, "ham") > 0 { c.tasto("tasto2", "", tr!("Dimentica tutto"), |a| a.chiedi(&tr!("Dimentica tutto"), &tr!("Dimenticare tutto quello che il filtro ha imparato?"), &tr!("Dimentica tutto"), true, |a| foglio::manda(a, "DELETE", "api/spam".into(), Value::Null, posta, |a, v| { metti("spam", v); a.rinfresca() }))); }
}
fn di_argomenti(a: &Rc<App>, metodo: &'static str, via: String, corpo: Value) { foglio::manda(a, metodo, format!("api/topics{via}"), corpo, posta, |a, v| { metti("argomenti", v); for k in ["categoria", "nome categoria", "dove categoria", "parole categoria"] { togli(k) } togli("regole categoria"); a.cartelle(); a.rinfresca() }) }
fn argomenti(c: &mut Carta) {
    let Some(j) = dato("argomenti").filter(|j| j["available"] == true) else { return };
    let acceso = j["on"] == true;
    c.scheda(); c.si(tr!("Dividi le mail in categorie"), tr!("Lavoro, acquisti, banca, bollette… Le mail restano dove sono: le categorie sono un altro modo di vederle, nel menu. Il server impara dalle tue mail e dalle tue correzioni, e niente esce da lì."), acceso, |a, si| di_argomenti(a, "PUT", "/settings".into(), json!({"on": si})));
    if !acceso { return }
    if j["preparing"] == true { c.testo(tr!("Sto leggendo le mail per dividerle: fra poco compaiono anche i numeri.")); }
    for t in lista(&j["topics"]) {
        let (id, nome, nascosta) = (s(&t, "id").to_string(), s(&t, "name").to_string(), t["hidden"] == true);
        if v("categoria") == id { modulo_categoria(c, id); continue }
        let mut r = Voce::di(&nome).icona("i_categorie"); if n(&t, "total") > 0 { r = r.valore(crate::altro::numero(n(&t, "total"))) }
        let (i1, i2, i3) = (crate::api::q(&id), id.clone(), crate::api::q(&id));
        let regole = t["rules"].clone(); let n2 = nome.clone();
        c.voce(r.con(if nascosta { "i_occhio_no" } else { "i_occhio" }, if nascosta { tr!("Mostra nel menu") } else { tr!("Nascondi dal menu") }, move |a| di_argomenti(a, "PUT", format!("/{i1}/menu"), json!({"on": nascosta})))
            .con("i_scrivi", tr!("Modifica"), move |a| { scrivi("categoria", &i2); scrivi("nome categoria", &n2); metti("regole categoria", if regole.is_array() { regole.clone() } else { json!([]) }); togli("parole categoria"); posta(a) })
            .con("i_elimina", tr!("Elimina"), move |a| { let id = i3.clone(); a.chiedi(&tr!("Eliminare la categoria “{0}”?", nome), &tr!("Le mail non si toccano: restano nelle loro cartelle."), &tr!("Elimina"), true, move |a| di_argomenti(a, "DELETE", format!("/{id}"), Value::Null)) }));
    }
    if v("categoria") == "nuova" { modulo_categoria(c, String::new()) } else { c.tasto("tasto2", "i_piu", tr!("Aggiungi una categoria"), |a| { scrivi("categoria", "nuova"); scrivi("nome categoria", ""); metti("regole categoria", json!([])); togli("parole categoria"); posta(a) }); }
    if n(&j, "removed") > 0 { c.tasto("tasto2", "", tr!("Rimetti quelle di serie"), |a| di_argomenti(a, "POST", "/defaults".into(), Value::Null)); }
    let l = lista(&j["suggestions"]);
    if !l.is_empty() { c.testo(tr!("Scrivono spesso e non sono in nessuna categoria:")); }
    for p in l { let (nome, parole) = (s(&p, "name").to_string(), s(&p, "words").to_string()); c.voce(Voce::di(&nome).nota(&parole).con("i_piu", tr!("Aggiungi una categoria"), move |a| di_argomenti(a, "POST", String::new(), json!({"name": nome, "rules": [regola("from", &parole)]})))); }
}
/// Name and rules of a category, new (empty id) or already there.
fn modulo_categoria(c: &mut Carta, id: String) {
    c.campo("nome categoria", tr!("Nome della categoria"), "", "");
    for (i, r) in lista(&dato("regole categoria").unwrap_or_default()).iter().enumerate() { c.voce(Voce::di(descrivi(r)).con("i_chiudi", tr!("Togli questa regola"), move |a| { let mut l = lista(&dato("regole categoria").unwrap_or_default()); if i < l.len() { l.remove(i); } metti("regole categoria", l.into()); posta(a) })); }
    let dove = if c_e("dove categoria") { v("dove categoria") } else { "any".into() };
    c.testo(tr!("Regola precisa, se vuoi: le mail con queste parole vanno sempre qui.")).scelta(tr!("Dove cercare"), posti(), &dove, |a, k| { scrivi("dove categoria", k); posta(a) }).campo("parole categoria", tr!("Parola o frase"), "", "");
    // What is still being typed counts too.
    let tutte = move || { let mut l = lista(&dato("regole categoria").unwrap_or_default()); if v("parole categoria").trim().chars().count() >= 2 { l.push(regola(&dove, &v("parole categoria"))) } l };
    { let tutte = tutte.clone(); c.tasto("tasto2", "i_piu", tr!("Un’altra regola"), move |a| { metti("regole categoria", tutte().into()); togli("parole categoria"); posta(a) }); }
    c.tasto("tasto", "", tr!("Salva"), move |a| { let nome = v("nome categoria").trim().to_string(); if nome.is_empty() { return a.di(&tr!("Dai un nome alla categoria.")) } let (m, via) = if id.is_empty() { ("POST", String::new()) } else { ("PUT", format!("/{}", crate::api::q(&id))) }; di_argomenti(a, m, via, json!({"name": nome, "rules": tutte()})) });
    c.tasto("tasto2", "", tr!("Annulla"), |a| { togli("categoria"); posta(a) });
}
fn quante_parole() -> usize { v("quante parole").parse().unwrap_or(1) }
fn stelle(c: &mut Carta) {
    let Some(j) = dato("regole") else { return };
    c.scheda(); c.titolo(tr!("Contrassegna da sola le mail con queste parole"));
    for r in lista(&j) { let id = crate::api::q(s(&r, "id")); c.voce(Voce::di(descrivi(&r)).icona("i_stella").con("i_chiudi", tr!("Togli questa regola"), move |a| foglio::manda(a, "DELETE", format!("api/star-rules/{id}"), Value::Null, posta, |_, v| metti("regole", v)))); }
    let quante = quante_parole();
    for i in 0..quante {
        let k = format!("dove {i}"); let dove = if c_e(&k) { v(&k) } else { "any".into() };
        c.scelta(tr!("Dove cercare"), posti(), &dove, move |a, x| { scrivi(&k, x); posta(a) });
        c.campo(&format!("parola {i}"), "", if dove == "from" { "@example.com".into() } else { tr!("Parola o frase") }, "");
    }
    if quante > 1 { c.schede(vec![tr!("Ci sono tutte"), tr!("Ne basta una")], c_e("ne basta una") as usize, |a, i| { if i == 1 { scrivi("ne basta una", "1") } else { togli("ne basta una") } posta(a) }); }
    c.si(tr!("Vale anche per le ultime 500 mail di ogni casella"), "", c_e("anche prima"), |a, si| { if si { scrivi("anche prima", "1") } else { togli("anche prima") } posta(a) });
    if quante < 10 { c.tasto("tasto2", "i_piu", tr!("Un’altra parola"), |a| { scrivi("quante parole", (quante_parole() + 1).to_string()); posta(a) }); }
    c.tasto("tasto", "", tr!("Salva la regola"), |a| {
        let l: Vec<(String, String)> = (0..quante_parole()).map(|i| (if c_e(&format!("dove {i}")) { v(&format!("dove {i}")) } else { "any".into() }, v(&format!("parola {i}")).trim().to_string())).filter(|x| !x.1.is_empty()).collect();
        if l.is_empty() || l.iter().any(|x| x.1.chars().count() < 2) { return a.di(&tr!("Scrivi almeno due lettere.")) }
        foglio::manda(a, "POST", "api/star-rules".into(), json!({"all": !c_e("ne basta una"), "existing": c_e("anche prima"), "conditions": l.iter().map(|(d, t)| json!({"in": d, "words": t})).collect::<Vec<_>>()}), posta, |a, r| {
            for i in 0..quante_parole() { togli(&format!("dove {i}")); togli(&format!("parola {i}")) } togli("quante parole");
            let mute = lista(&r["unreachable"]).iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>().join(", ");
            let mut t = if n(&r, "starred") > 0 { tr!("Regola salvata. Mail contrassegnate adesso: {0}.", n(&r, "starred")) } else { tr!("Regola salvata: vale per le mail che arrivano da ora.") };
            if !mute.is_empty() { t += " "; t += &tr!("Queste caselle non hanno risposto: {0}.", mute) }
            metti("regole", r["rules"].clone()); a.di(&t); a.rinfresca();
        });
    });
    c.testo(tr!("Basta l’inizio della parola: “fattur” trova fattura e fatture. Maiuscole e accenti non contano. Se togli la stella a mano, la regola non la rimette."));
}
fn dischi(c: &mut Carta) {
    let Some(j) = dato("dischi") else { return };
    let (miei, altri) = (lista(&j["drives"]), lista(&j["available"]));
    if miei.is_empty() && altri.is_empty() { return }
    c.scheda(); c.titolo(tr!("File troppo grandi per una mail"));
    for x in miei { let (id, nome) = (crate::api::q(s(&x, "id")), crate::carico::disco(s(&x, "kind")).to_string()); c.voce(Voce::di(format!("{nome} · {}", s(&x, "email"))).con("", tr!("Scollega"), move |a| { let id = id.clone(); a.chiedi(&tr!("Scollegare {0}?", nome), &tr!("I file già caricati e i loro link restano."), &tr!("Scollega"), true, move |a| foglio::manda(a, "DELETE", format!("api/drives/{id}"), Value::Null, posta, |_, v| metti("dischi", v))) })); }
    for chi in ["google", "microsoft"] { if altri.iter().any(|x| x == chi) {
        if v("disco") == chi { dal_sito::pulsante(c, chi, dal_sito::Che::File, json!({"email": "", "displayName": "", "color": ""}), posta, |a, t| { togli("disco"); if let Some(t) = t { a.di(&t) } posta(a); foglio::chiedi(a, "api/drives", "dischi", posta) }); }
        else { c.tasto("tasto2", if chi == "google" { "i_google" } else { "i_microsoft" }, tr!("Collega {0}", crate::carico::disco(chi)), move |a| { togli("aspetto"); scrivi("disco", chi); posta(a) }); }
    } }
    c.testo(tr!("Vanno nel tuo spazio e nella mail resta un link di sola lettura. Posta te lo chiede ogni volta, prima di caricare."));
}
fn firme(a: &App, c: &mut Carta) {
    let caselle: Vec<(String, String)> = a.p.borrow().caselle.iter().map(|c: &stato::Casella| (c.id.clone(), c.vista().to_string())).collect();
    let sue = pref(a, "signatures");
    let id = v("firma di");
    c.scheda(); c.titolo(tr!("Firma"));
    if caselle.len() > 1 { let l = std::iter::once((String::new(), tr!("Tutte le caselle"))).chain(caselle.iter().map(|(k, n)| (k.clone(), if sue[k].is_string() { format!("{n} {}", tr!("(diversa)")) } else { n.clone() }))).collect(); c.scelta(tr!("Casella della firma"), l, &id, |a, k| { scrivi("firma di", k); togli("firma"); posta(a) }); }
    let sua = sue[&id].is_string();
    if !id.is_empty() { let (k, tutte, comune) = (id.clone(), sue.clone(), pref(a, "signature")); c.si(tr!("Firma diversa per questa casella"), "", sua, move |a, si| { let mut t = if tutte.is_object() { tutte.clone() } else { json!({}) }; if si { t[&k] = comune.clone() } else if let Some(o) = t.as_object_mut() { o.remove(&k); } togli("firma"); a.preferenza_poi("signatures", t, posta) }); if !sua { return } }
    let ora = if id.is_empty() { pref(a, "signature") } else { sue[&id].clone() };
    c.area("firma", "", ora.as_str().unwrap_or("")).tasto("tasto2", "", tr!("Salva"), move |a| {
        let t: Value = v("firma").into();
        let dopo = |a: &Rc<App>| { a.di(&tr!("Firma salvata")); posta(a) };
        if id.is_empty() { a.preferenza_poi("signature", t, dopo) } else { let mut l = sue.clone(); l[&id] = t; a.preferenza_poi("signatures", l, dopo) }
    });
}

// ---- notifications and this computer ----

fn di_avvisi(a: &Rc<App>) {
    let mut c = carta(a, "avvisi");
    let acceso = a.dati.leggi().avvisi;
    c.scheda(); c.titolo(tr!("Su questo dispositivo")).si(tr!("Avvisami della posta nuova"), tr!("Il programma resta collegato al tuo server, anche chiuso accanto all’orologio."), acceso, |a, si| { a.dati.cambia(|i| i.avvisi = si); avvisi::sveglia(); vassoio::aggiorna(a); di_avvisi(a) });
    if acceso { si(a, &mut c, tr!("Solo per i messaggi di persone"), String::new(), "notifyPeopleOnly", di_avvisi); fra(a, &mut c, tr!("Cosa mostrano"), "notificationContent", vec![("preview".into(), tr!("Mittente, oggetto e inizio del messaggio")), ("full".into(), tr!("Mittente e oggetto")), ("minimal".into(), tr!("Con privacy: solo “Nuovo messaggio” e la casella"))], di_avvisi); }
    mostra(c, a, "avvisi");
}
fn computer(a: &Rc<App>) {
    let i = a.dati.leggi();
    let mut c = carta(a, "computer");
    c.scheda(); c.si(tr!("Avvia insieme al PC"), tr!("Si apre nascosta, accanto all’orologio, e avvisa della posta nuova."), avvio::col_pc(), |a, si| { if let Err(e) = avvio::cambia(si) { a.di(&e.to_string()) } vassoio::aggiorna(a); computer(a) });
    if cfg!(windows) { c.si(tr!("Chiedi Windows Hello per aprire"), tr!("Impronta, volto o PIN all’avvio e dopo cinque minuti senza usarla."), i.blocco, |a, si| { blocco::cambia(a, si); computer(a) }); }
    c.scheda(); c.titolo(format!("Posta {}", env!("CARGO_PKG_VERSION"))).testo(tr!("Posta è software libero (AGPL-3.0), derivato da {0}.", "Ratatoskr"));
    c.tasto("tasto2", "i_aggiorna", tr!("Cerca aggiornamenti"), |a| { a.di(&tr!("Cerco…")); aggiorna::cerca_ora() });
    if c_e("da dove") {
        c.campo("repo", tr!("Repo su GitHub"), "", &aggiorna::dove(&a.dati)).segreto("gettone", tr!("Token di GitHub"), if a.dati.gettone().is_some() { tr!("Non cambiato") } else { tr!("Solo se la repo è privata") });
        c.testo(tr!("Da qualunque parte arrivino, si installano solo versioni firmate con la chiave di questa app.")).errore(v("esito"));
        c.tasto("tasto", "", tr!("Salva e prova"), |a| {
            let (r, g) = (v("repo").trim().to_string(), v("gettone").trim().to_string());
            let repo = aggiorna::repo(&r);
            if !r.is_empty() && repo.is_none() { scrivi("esito", tr!("Questa non è una repo di GitHub.")); return computer(a) }
            if !g.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') { scrivi("esito", tr!("Questo non sembra un token di GitHub.")); return computer(a) }
            a.dati.cambia(|i| i.repo = repo); if !g.is_empty() { a.dati.metti_gettone(Some(g)); togli("gettone") }
            scrivi("esito", tr!("Provo…")); computer(a);
            let d = a.dati.clone();
            a.fai(async move { Ok(aggiorna::assaggia(d).await) }, |a, r| if let Ok(r) = r && foglio::qui("impostazioni/computer") { scrivi("esito", r.unwrap_or_else(|e| e)); computer(a) });
        });
    } else { c.tasto("tasto2", "", tr!("Da dove si aggiorna"), |a| { scrivi("da dove", "1"); computer(a) }); }
    c.scheda(); c.titolo(tr!("Server")).testo(tr!("Per usare un altro server esci e scrivi il suo indirizzo."));
    c.tasto("rosso", "i_esci", tr!("Esci"), |a| { foglio::chiudi(a); a.f.invoke_piede("esci".into()) });
    mostra(c, a, "computer");
}
pub fn sicurezza(a: &Rc<App>) { let mut c = carta(a, "sicurezza"); sic::schede(a, &mut c); mostra(c, a, "sicurezza") }
pub fn assistenti(a: &Rc<App>) { let mut c = carta(a, "assistenti"); sic::schede_assistenti(a, &mut c); mostra(c, a, "assistenti") }
pub fn accessi(a: &Rc<App>) { let mut c = carta(a, "accessi"); sic::schede_accessi(a, &mut c); mostra(c, a, "accessi") }

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn regole_e_attese() {
        assert_eq!(descrivi(&json!({"all": true, "conditions": [{"in": "subject", "words": "fattura"}, {"in": "from", "words": "@example.com"}]})), "Oggetto: “fattura” e Mittente: “@example.com”");
        assert!(descrivi(&json!({"all": false, "conditions": [{"in": "any", "words": "a"}, {"in": "any", "words": "b"}]})).contains(" oppure "));
        assert_eq!(regola("from", " x "), json!({"all": true, "conditions": [{"in": "from", "words": "x"}]}));
        assert_eq!((attesa(0), attesa(30), attesa(60), attesa(120)), (tr!("Non aspettare: parte subito"), "30 secondi".into(), "1 minuto".into(), "2 minuti".into()));
    }
    #[test]
    fn schede_con_nome() { for k in SCHEDE { assert!(!nome(k).is_empty()) } }
}

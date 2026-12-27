//! The calendar: month, week or list, the events and the connected calendars. The sums are in `eventi.rs`.
use crate::{Blocco, C, G, Giorno, Impegno, app::App, dal_sito, eventi::{self, Evento, Modulo, data, del_giorno, oggi}, foglio::{self, Carta, Voce, dato, lista, qui, s, v}, temi, tempo};
use chrono::{Datelike, Days, Local, Months, NaiveDate, TimeZone, Timelike};
use serde_json::{Value, json};
use slint::{Color, ComponentHandle, ModelRc, VecModel};
use std::{cell::RefCell, rc::Rc};

#[derive(Default)]
struct Cal { giorno: Option<NaiveDate>, fonti: Option<Vec<Value>>, eventi: Vec<Evento>, errori: Vec<String>, letto: String, aperto: bool, /** The event being changed and how it was. */ evento: Option<Evento>, modulo: Option<Modulo>, prima: Option<Modulo> }
thread_local!(static K: RefCell<Cal> = RefCell::default());
const NOME: &str = "calendario";
fn modello<T: Clone + 'static>(l: Vec<T>) -> ModelRc<T> { ModelRc::new(VecModel::from(l)) }
/// Another page takes its place.
pub fn via() { K.with_borrow_mut(|k| k.aperto = false) }
fn giorno() -> NaiveDate { K.with_borrow(|k| k.giorno).unwrap_or_else(oggi) }
fn agende() -> Vec<Value> { K.with_borrow(|k| k.fonti.iter().flatten().flat_map(|f| lista(&f["calendars"])).collect()) }
fn vista(a: &App) -> usize { a.dati.leggi().vista_calendario.min(2) }
fn giorni(a: &App) -> Vec<NaiveDate> { let g = giorno(); match vista(a) { 0 => eventi::mese(g), 1 => eventi::fila(eventi::lunedi(g), 7), _ => eventi::fila(g, 42) } }
fn grande(t: String) -> String { let mut c = t.chars(); c.next().map_or(String::new(), |p| p.to_uppercase().collect::<String>() + c.as_str()) }
fn nome(g: NaiveDate) -> String { format!("{} {} {}", tempo::giorno(g.weekday().num_days_from_monday(), true), g.day(), tempo::mese(g.month(), true)) }
fn tinta_di(a: &App, e: &Evento, l: &[Value]) -> Color { l.iter().find(|x| x["id"] == e.v["calendarId"]).map_or_else(|| a.f.global::<C>().get_tenue(), |x| temi::da_testo(s(x, "color"))) }

pub fn apri(a: &Rc<App>) {
    foglio::apri(a, NOME);
    K.with_borrow_mut(|k| { k.aperto = true; k.letto.clear(); k.giorno.get_or_insert_with(oggi); });
    disegna(a);
    leggi_fonti(a);
}
fn leggi_fonti(a: &Rc<App>) {
    let api = a.api.clone();
    a.fai(async move { api.leggi("api/calendars").await }, |a, r| {
        match r { Ok(v) => fonti(v), Err(e) => K.with_borrow_mut(|k| k.errori = vec![e.spiega()]) }
        if qui(NOME) { disegna(a); leggi(a, true) }
    });
}
fn fonti(v: Value) { K.with_borrow_mut(|k| { k.fonti = Some(lista(&v)); k.errori.clear(); k.letto.clear() }) }
/// `presto`: first what the server has ready, then the current ones.
fn leggi(a: &Rc<App>, presto: bool) {
    if agende().is_empty() { K.with_borrow_mut(|k| k.eventi.clear()); return }
    let g = giorni(a);
    let ist = |d: NaiveDate| Local.from_local_datetime(&d.and_hms_opt(0, 0, 0).unwrap()).earliest().map(|t| tempo::iso(t.timestamp_millis())).unwrap_or_default();
    let quale = format!("from={}&to={}&tz={}", crate::api::q(&ist(g[0])), crate::api::q(&ist(g[g.len() - 1] + Days::new(1))), crate::api::q(&eventi::fuso()));
    if K.with_borrow(|k| k.letto == quale) { return }
    K.with_borrow_mut(|k| k.letto = quale.clone());
    foglio::scrivi("leggo", "1");
    let (api, via) = (a.api.clone(), format!("api/events?{quale}{}", if presto { "&fast=1" } else { "" }));
    a.fai(async move { api.leggi(&via).await }, move |a, r| {
        if K.with_borrow(|k| k.letto != quale) { return }
        foglio::togli("leggo");
        let mut ancora = false;
        K.with_borrow_mut(|k| match r {
            Ok(v) => { ancora = presto && v["stale"] == true; k.eventi = lista(&v["events"]).into_iter().filter_map(|e| Evento::di(e, &Local)).collect(); k.errori = lista(&v["errors"]).iter().map(|e| format!("{}: {}", s(e, "name"), s(e, "error"))).collect() }
            Err(e) => { k.letto.clear(); k.errori = vec![e.spiega()] }
        });
        if qui(NOME) { disegna(a); if ancora { rileggi(a) } }
    });
}
fn rileggi(a: &Rc<App>) { K.with_borrow_mut(|k| k.letto.clear()); leggi(a, false) }
fn vai(a: &Rc<App>, g: NaiveDate) { K.with_borrow_mut(|k| k.giorno = Some(g)); disegna(a); leggi(a, true) }
fn sposta(a: &Rc<App>, avanti: bool) {
    let g = giorno();
    vai(a, match (vista(a), avanti) { (0, true) => g + Months::new(1), (0, false) => g - Months::new(1), (1, true) => g + Days::new(7), (1, false) => g - Days::new(7), (_, true) => g + Days::new(42), (_, false) => g - Days::new(42) });
}

fn disegna(a: &Rc<App>) {
    if !K.with_borrow(|k| k.aperto) { return }
    let (g, qual, sett) = (giorno(), vista(a), giorni(a));
    let fila = |da: NaiveDate, b: NaiveDate| format!("{} – {}", tempo::giorno_mese(da), tempo::giorno_mese(b));
    let titolo = if qual == 0 { grande(format!("{} {}", tempo::mese(g.month(), true), g.year())) } else { fila(sett[0], sett[sett.len() - 1]) };
    let l = agende();
    let (ev, errori, pronte) = K.with_borrow(|k| (k.eventi.clone(), k.errori.clone(), k.fonti.is_some()));
    let mut c = Carta::nuova(titolo).larga().attesa(foglio::c_e("leggo") || !pronte && errori.is_empty());
    c.sopra("tasto2", "", tr!("Oggi"), true, |a, _| vai(a, oggi()));
    c.sopra("", "i_sinistra", tr!("Indietro"), false, |a, _| sposta(a, false)).sopra("", "i_destra", tr!("Avanti"), false, |a, _| sposta(a, true));
    if l.iter().any(|x| x["writable"] == true) { c.sopra("tasto", "i_piu", tr!("Nuovo evento"), true, |a, _| nuovo(a, giorno(), None)); }
    c.scheda();
    for e in errori { c.errore(e); }
    if pronte && l.is_empty() { c.titolo(tr!("Ancora nessun calendario.")).tasto("tasto", "i_calendario_piu", tr!("Collega un calendario"), gestisci); return c.mostra(a, NOME) }
    c.schede(vec![tr!("Mese"), tr!("Settimana"), tr!("Elenco")], qual, |a, n| { a.dati.cambia(|i| i.vista_calendario = n); disegna(a); leggi(a, true) });
    let ora = oggi();
    let griglia = a.f.global::<G>();
    griglia.set_settimana(modello((0..7).map(|n| tempo::giorno(n, false).into()).collect()));
    if qual < 2 {
        griglia.set_giorni(modello(sett.iter().map(|d| {
            let suoi: Vec<_> = del_giorno(&ev, *d).into_iter().filter(|(_, e)| qual == 0 || e.intero).collect();
            Giorno { id: d.to_string().into(), numero: d.day() as i32, nome: if qual == 0 { nome(*d) } else { tempo::giorno(d.weekday().num_days_from_monday(), false).into() }.into(), oggi: *d == ora, scelto: *d == g, fuori: d.month() != g.month(), altri: (suoi.len() as i32 - 3).max(0),
                impegni: modello(suoi.iter().take(3).map(|(i, e)| Impegno { id: i.to_string().into(), titolo: if e.intero { e.titolo() } else { format!("{} {}", e.da.format("%H:%M"), e.titolo()) }.into(), tinta: tinta_di(a, e, &l) }).collect()) }
        }).collect()));
    }
    if qual == 1 {
        griglia.set_blocchi(modello(sett.iter().enumerate().flat_map(|(i, d)| eventi::posti(&ev, *d).into_iter().map(|p| { let e = &ev[p.quale]; Blocco { id: p.quale.to_string().into(), titolo: e.titolo().into(), ora: e.quando().into(), tinta: tinta_di(a, e, &l), giorno: i as i32, da: p.da, a: p.a, colonna: p.colonna, colonne: p.colonne } }).collect::<Vec<_>>()).collect()));
        let h = Local::now(); griglia.set_adesso((h.hour() * 60 + h.minute()) as i32); griglia.set_oggi(sett.iter().position(|d| *d == ora).map_or(-1, |n| n as i32));
    }
    if qual < 2 { let sett = sett.clone(); c.griglia(if qual == 0 { "mese" } else { "settimana" }, move |a, che, x| match che {
        "giorno" => if let Some(d) = data(x) { if d.month() != giorno().month() { vai(a, d) } else { K.with_borrow_mut(|k| k.giorno = Some(d)); disegna(a) } },
        "nuovo" => if let Some(d) = data(x) { nuovo(a, d, None) },
        "ora" => if let Some((d, h)) = x.split_once(' ').and_then(|(d, h)| Some((*sett.get(d.parse::<usize>().ok()?)?, h.parse().ok()?))) { nuovo(a, d, Some(h)) },
        _ => apri_evento(a, x.parse().unwrap_or(usize::MAX)),
    }); }
    let detto = |d: NaiveDate| if d == ora { tr!("Oggi, {0}", nome(d)) } else { grande(nome(d)) };
    let voce = |i: usize, e: &Evento| { let luogo = s(&e.v, "location"); let mut nota = e.quando(); if !luogo.trim().is_empty() { nota += &format!(" · {luogo}") } if e.si_ripete() { nota += &format!(" · {}", tr!("Si ripete")) } Voce::di(e.titolo()).nota(nota).tinta(tinta_di(a, e, &l)).tocco(move |a| apri_evento(a, i)) };
    if qual < 2 {
        c.scheda(); c.titolo(detto(g));
        let suoi = del_giorno(&ev, g);
        if suoi.is_empty() { c.testo(tr!("Niente in programma.")); }
        for (i, e) in suoi { c.voce(voce(i, e)); }
    } else {
        if ev.is_empty() && !foglio::c_e("leggo") { c.testo(tr!("Niente in programma nelle prossime sei settimane.")); }
        for d in &sett { let suoi = del_giorno(&ev, *d); if suoi.is_empty() { continue } c.scheda(); c.titolo(detto(*d)); for (i, e) in suoi { c.voce(voce(i, e)); } }
    }
    c.scheda(); c.titolo(tr!("Calendari"));
    for x in &l { let y = x.clone(); c.si(s(x, "name"), if x["writable"] == true { String::new() } else { tr!("sola lettura") }, x["visible"] == true, move |a, si| { let mut y = y.clone(); y["visible"] = si.into(); salva_agenda(a, &y, disegna) }); }
    c.tasto("tasto2", "i_impostazioni", tr!("Gestisci i calendari"), gestisci);
    c.mostra(a, NOME);
}
fn salva_agenda(a: &Rc<App>, x: &Value, ridisegna: fn(&Rc<App>)) { foglio::manda(a, "PUT", format!("api/calendars/{}", crate::api::q(s(x, "id"))), json!({"name": x["name"], "color": x["color"], "visible": x["visible"]}), ridisegna, |a, v| { fonti(v); if qui(NOME) { rileggi(a) } }) }

// ---- an event ----

fn nuovo(a: &Rc<App>, g: NaiveDate, alle: Option<u32>) {
    let l: Vec<Value> = agende().into_iter().filter(|x| x["writable"] == true).collect();
    if l.is_empty() { return a.di(&tr!("I calendari collegati si possono solo leggere.")) }
    let ultimo = a.dati.leggi().ultimo_calendario;
    let c = l.iter().find(|x| x["id"] == ultimo.as_str()).or_else(|| l.iter().find(|x| x["visible"] == true)).unwrap_or(&l[0]);
    apri_modulo(a, None, Modulo::nuovo(s(c, "id"), g, Local::now().naive_local(), alle));
}
fn apri_evento(a: &Rc<App>, i: usize) {
    let Some(e) = K.with_borrow(|k| k.eventi.get(i).cloned()) else { return };
    if e.cambia() { let m = Modulo::di(&e); return apri_modulo(a, Some(e), m) }
    let mut c = Carta::nuova(e.titolo()).indietro(apri);
    c.scheda(); c.titolo(format!("{} {}\n{}", grande(nome(e.primo)), e.primo.year(), e.quando()));
    for (k, n) in [("location", tr!("Luogo")), ("description", tr!("Note"))] { if !s(&e.v, k).trim().is_empty() { c.scheda(); c.titolo(n).testo(s(&e.v, k)); } }
    invitati(&mut c, &e);
    c.testo(tr!("{0}: questo calendario si può solo leggere.", agende().iter().find(|x| x["id"] == e.v["calendarId"]).map(|x| s(x, "name").to_string()).unwrap_or_default()));
    foglio::apri(a, "evento"); c.mostra(a, "evento");
}
fn invitati(c: &mut Carta, e: &Evento) {
    let l: Vec<String> = lista(&e.v["attendees"]).iter().filter_map(|x| x.as_str().map(Into::into)).collect();
    if l.is_empty() { return }
    c.scheda(); c.titolo(tr!("Invitati")).testo(l.join(", "));
    if let Some(o) = e.v["organizer"].as_str() { c.testo(tr!("Organizza {0}", o)); }
}
fn apri_modulo(a: &Rc<App>, e: Option<Evento>, m: Modulo) {
    foglio::apri(a, "evento");
    K.with_borrow_mut(|k| { k.prima = e.is_some().then(|| m.clone()); k.evento = e; k.modulo = Some(m) });
    foglio::scrivi("iniziale", "1");
    modulo(a);
}
/// What is typed goes into the form; a date that can't be read is the error.
fn raccogli() -> Result<Modulo, String> {
    let mut m = K.with_borrow(|k| k.modulo.clone()).ok_or_else(String::new)?;
    if !foglio::c_e("titolo") { return Ok(m) }
    m.titolo = v("titolo"); m.luogo = v("luogo"); m.note = v("note");
    let anno = oggi().year();
    let g = |k: &str| eventi::leggi_giorno(&v(k), anno).ok_or_else(|| tr!("“{0}” non è una data: scrivila come 27/12/2026.", v(k)));
    let h = |k: &str, ora| if m.intero || !foglio::c_e(k) { Ok(ora) } else { eventi::leggi_ora(&v(k)).ok_or_else(|| tr!("“{0}” non è un’ora: scrivila come 9:30.", v(k))) };
    let (d, t) = (g("dal")?, h("alle da", m.alle_da)?);
    let (al, alle) = (g("al")?, h("alle a", m.alle_a)?);
    let fine_toccata = al != m.al || alle != m.alle_a;
    if (d, t) != (m.dal, m.alle_da) { m = m.con_inizio(d, t) }
    if fine_toccata { m.al = al; m.alle_a = alle }
    if foglio::c_e("fino") { m.fino_al = if v("fino").trim().is_empty() { None } else { Some(g("fino")?) } }
    Ok(m)
}
/// Changes the form with what was typed so far, then draws it again.
fn cambia(a: &Rc<App>, f: impl FnOnce(&mut Modulo)) {
    match raccogli() { Ok(mut m) => { f(&mut m); K.with_borrow_mut(|k| k.modulo = Some(m)); for k in ["dal", "alle da", "al", "alle a", "fino"] { foglio::togli(k) } modulo(a) } Err(e) => a.di(&e) }
}
fn modulo(a: &Rc<App>) {
    let Some((m, e, prima)) = K.with_borrow(|k| Some((k.modulo.clone()?, k.evento.clone(), k.prima.clone()))) else { return };
    let mut c = Carta::nuova(if e.is_none() { tr!("Nuovo evento") } else { tr!("Modifica evento") }).indietro(|a| if cambiato() { a.chiedi(&tr!("Butta via"), &tr!("Le modifiche non sono salvate."), &tr!("Butta via"), true, apri) } else { apri(a) });
    let serie = e.as_ref().is_some_and(|e| e.si_ripete() && !e.volta());
    let volta = e.as_ref().is_some_and(|e| e.volta());
    c.scheda();
    if serie { c.testo(tr!("Fa parte di una serie: le modifiche valgono per tutte le volte.")); }
    if volta { c.testo(tr!("È una volta cambiata a mano: le modifiche valgono solo per questa.")); }
    if e.as_ref().is_some_and(|e| !lista(&e.v["attendees"]).is_empty()) { c.testo(tr!("Ci sono invitati: Posta non li avvisa dei cambiamenti. Il servizio del calendario potrebbe farlo da solo.")); }
    c.campo("titolo", tr!("Titolo"), "", &m.titolo);
    c.scheda();
    c.si(tr!("Tutto il giorno"), "", m.intero, |a, si| cambia(a, |m| m.intero = si));
    let h = |t: chrono::NaiveTime| t.format("%H:%M").to_string();
    c.campo("dal", tr!("Inizio"), "27/12/2026", &eventi::scritto(m.dal));
    if !m.intero { c.campo("alle da", tr!("Dalle"), "9:30", &h(m.alle_da)); }
    c.campo("al", tr!("Fine"), "27/12/2026", &eventi::scritto(m.al));
    if !m.intero { c.campo("alle a", tr!("Alle"), "10:30", &h(m.alle_a)); }
    if !volta {
        c.scheda();
        let mut l = vec![(String::new(), tr!("Mai"))];
        if prima.as_ref().is_some_and(|p| p.ripeti == "custom") { l.push(("custom".into(), tr!("Come ora (regola particolare)"))) }
        l.extend([("daily".into(), tr!("Ogni giorno")), ("weekly".into(), tr!("Ogni settimana")), ("monthly".into(), tr!("Ogni mese")), ("yearly".into(), tr!("Ogni anno"))]);
        c.scelta(tr!("Si ripete"), l, &m.ripeti, |a, k| { let k = k.to_string(); cambia(a, |m| { if k.is_empty() { m.fino_al = None } m.ripeti = k }) });
        if !m.ripeti.is_empty() && m.ripeti != "custom" { c.campo("fino", tr!("Fino al (facoltativo)"), tr!("Per sempre"), &m.fino_al.map(eventi::scritto).unwrap_or_default()); }
        if serie && m.ripeti.is_empty() { c.errore(tr!("Resta solo questo appuntamento: le altre volte, anche quelle passate, spariscono.")); }
    }
    c.scheda();
    let l = agende();
    let mio = l.iter().find(|x| x["id"] == m.calendario.as_str()).map(|x| s(x, "name").to_string()).unwrap_or_default();
    if e.is_none() { c.scelta(tr!("Calendario"), l.iter().filter(|x| x["writable"] == true).map(|x| (s(x, "id").into(), s(x, "name").into())).collect(), &m.calendario, |a, k| { let k = k.to_string(); cambia(a, |m| m.calendario = k) }); } else { c.testo(tr!("Calendario") + ": " + &mio); }
    c.campo("luogo", tr!("Luogo"), "", &m.luogo).area("note", tr!("Note"), &m.note);
    if let Some(e) = &e { invitati(&mut c, e); }
    if let Some(e) = e {
        let (ripete, titolo) = (e.si_ripete(), e.titolo());
        c.sotto_menu("rosso", "i_elimina", tr!("Elimina"), move |a, (x, y)| if ripete { a.apri_menu(x, y + 110.0, vec![crate::app::voce("una", "i_elimina", tr!("Solo questa volta")), crate::app::voce("serie", "i_ripeti", tr!("Tutta la serie"))], |a, k| elimina(a, k == "una")) } else { a.chiedi(&tr!("Eliminare questo evento?"), &titolo, &tr!("Elimina"), true, |a| elimina(a, false)) });
    }
    c.sotto("tasto", "i_fatto", tr!("Salva"), salva);
    c.mostra(a, "evento");
}
fn cambiato() -> bool { let ora = raccogli(); K.with_borrow(|k| match (&ora, &k.prima, &k.modulo) { (Ok(m), Some(p), _) => m != p, (Ok(m), None, Some(_)) => !m.titolo.trim().is_empty() || !m.note.trim().is_empty(), _ => true }) }
fn salva(a: &Rc<App>) {
    let m = match raccogli() { Ok(m) => m, Err(e) => return a.di(&e) };
    let (e, prima) = K.with_borrow(|k| (k.evento.clone(), k.prima.clone()));
    if let Some(no) = m.errore(prima.as_ref()) { return a.di(&no) }
    let j = m.json(prima.as_ref(), &Local, &eventi::fuso());
    let (dal, cal, nuovo) = (m.dal, m.calendario.clone(), e.is_none());
    let (metodo, corpo) = match &e { None => ("POST", json!({"calendarId": m.calendario, "event": j})), Some(e) => ("PUT", json!({"target": e.bersaglio(), "event": j})) };
    foglio::manda(a, metodo, "api/events".into(), corpo, modulo, move |a, _| {
        if nuovo { a.dati.cambia(|i| i.ultimo_calendario = cal) }
        K.with_borrow_mut(|k| k.giorno = Some(dal));
        finito(a, &if nuovo { tr!("Evento creato") } else { tr!("Evento aggiornato") });
    });
}
fn elimina(a: &Rc<App>, una: bool) {
    let Some(e) = K.with_borrow(|k| k.evento.clone()) else { return };
    foglio::manda(a, "POST", "api/events/delete".into(), json!({"target": e.bersaglio(), "single": una, "tz": eventi::fuso()}), modulo, |a, _| finito(a, &tr!("Evento eliminato")));
}
/// What the server had ready is now old: straight to the current ones.
fn finito(a: &Rc<App>, t: &str) { a.di(t); foglio::apri(a, NOME); K.with_borrow_mut(|k| k.aperto = true); disegna(a); rileggi(a) }

// ---- the connected calendars ----

struct Servizio { nome: String, tipo: &'static str, url: Option<&'static str>, domini: &'static [&'static str], nota: String, sito: Option<&'static str> }
fn servizi() -> Vec<Servizio> {
    let x = |nome: String, tipo, url, domini, nota: String| Servizio { nome, tipo, url, domini, nota, sito: None };
    vec![
        Servizio { sito: Some("google"), ..x("Google".into(), "ics", None, &["gmail.com", "googlemail.com"], tr!("Sola lettura. In Google Calendar, dal computer: Impostazioni del calendario, «Integra calendario», copia l’«Indirizzo segreto in formato iCal».")) },
        x("iCloud".into(), "caldav", Some("https://caldav.icloud.com/"), &["icloud.com", "me.com", "mac.com"], tr!("Serve una password specifica per le app, da creare su account.apple.com.")),
        x(tr!("Outlook e Microsoft 365"), "ics", None, &["outlook.com", "outlook.it", "hotmail.com", "hotmail.it", "live.com", "live.it", "msn.com"], tr!("Sola lettura. In Outlook sul web: Impostazioni, Calendario, «Calendari condivisi», «Pubblica un calendario», copia il collegamento ICS. L’azienda può averlo disattivato.")),
        x("Yahoo".into(), "caldav", Some("https://caldav.calendar.yahoo.com/"), &["yahoo.com", "yahoo.it", "yahoo.de", "ymail.com"], tr!("Serve una password per le app.")),
        x("Infomaniak".into(), "caldav", Some("https://sync.infomaniak.com/"), &["ik.me", "ikmail.com", "etik.com"], tr!("Il nome utente e la password per le app sono nella pagina «Sincronizza» del calendario Infomaniak.")),
        x("Nextcloud".into(), "caldav", None, &[], tr!("Scrivi l’indirizzo del tuo Nextcloud; serve una password per le app, da Impostazioni, Sicurezza.")),
        x("Fastmail".into(), "caldav", Some("https://caldav.fastmail.com/dav/calendars"), &["fastmail.com", "fastmail.fm"], tr!("Serve una password per le app.")),
        x("GMX".into(), "caldav", Some("https://caldav.gmx.net/begenda/dav/users/"), &["gmx.de", "gmx.net", "gmx.at", "gmx.ch"], String::new()), x("WEB.DE".into(), "caldav", Some("https://caldav.web.de/begenda/dav/users/"), &["web.de"], String::new()),
        x("Posteo".into(), "caldav", Some("https://posteo.de:8443/"), &["posteo.de", "posteo.net"], String::new()), x("Aruba".into(), "caldav", Some("https://syncdav.aruba.it/"), &[], String::new()), x("AOL".into(), "caldav", Some("https://caldav.aol.com/"), &["aol.com"], String::new()),
        x(tr!("Altro CalDAV"), "caldav", None, &[], String::new()), x(tr!("Indirizzo iCal (.ics)"), "ics", None, &[], tr!("Sola lettura: festività, turni, calendari pubblicati.")),
    ]
}
fn gestisci(a: &Rc<App>) { foglio::apri(a, "calendari"); if K.with_borrow(|k| k.fonti.iter().flatten().next().is_none()) { scegli_servizio(a) } else { fonti_collegate(a) } }
fn dove(f: &Value) -> String {
    let mut l = if f["kind"] == "google" { vec![s(f, "user").to_string()] } else { vec![s(f, "host").to_string(), s(f, "user").to_string()] };
    if f["kind"] == "ics" { l.push(tr!("sola lettura")) }
    l.retain(|x| !x.is_empty()); l.join(" · ")
}
fn fonti_collegate(a: &Rc<App>) {
    let mut c = Carta::nuova(tr!("Calendari")).indietro(apri);
    c.sbagli();
    for f in K.with_borrow(|k| k.fonti.clone()).unwrap_or_default() {
        let id = s(&f, "id").to_string();
        c.scheda(); c.voce(Voce::di(s(&f, "name")).nota(dove(&f)).con("i_aggiorna", tr!("Cerca calendari nuovi"), move |a| foglio::manda(a, "POST", format!("api/calendar-sources/{}/refresh", crate::api::q(&id)), Value::Null, fonti_collegate, |_, v| fonti(v))));
        for x in lista(&f["calendars"]) {
            let k = format!("nome {}", s(&x, "id"));
            let y = x.clone();
            c.campo_invio(&k, "", tr!("Nome"), s(&x, "name"), { let k = k.clone(); move |a| { let mut y = y.clone(); y["name"] = v(&k).trim().into(); if !s(&y, "name").is_empty() { salva_agenda(a, &y, fonti_collegate) } } });
            let tinte: Vec<Color> = temi::TINTE.iter().map(|t| temi::rgb(t.1)).collect();
            let ora = temi::TINTE.iter().position(|t| temi::rgb(t.1) == temi::da_testo(s(&x, "color")));
            c.tinte(tinte, ora, move |a, n| { let mut y = x.clone(); y["color"] = format!("#{:06x}", temi::TINTE[n].1).into(); salva_agenda(a, &y, fonti_collegate) });
        }
        let (id, nome) = (s(&f, "id").to_string(), s(&f, "name").to_string());
        c.tasto("rosso", "", tr!("Scollega"), move |a| { let id = id.clone(); a.chiedi(&tr!("Scollega"), &tr!("Scollegare {0}? Gli eventi restano dove sono, qui non si vedranno più.", nome), &tr!("Scollega"), true, move |a| foglio::manda(a, "DELETE", format!("api/calendar-sources/{}", crate::api::q(&id)), Value::Null, fonti_collegate, |_, v| fonti(v))) });
    }
    c.scheda(); c.testo(tr!("Gli eventi restano sul loro servizio: Posta li legge al momento."));
    c.sotto("tasto", "i_piu", tr!("Collega un calendario"), scegli_servizio);
    c.mostra(a, "calendari");
}
fn scegli_servizio(a: &Rc<App>) {
    let vuoto = K.with_borrow(|k| k.fonti.iter().flatten().next().is_none());
    let mut c = Carta::nuova(tr!("Collega un calendario")).indietro(move |a| if vuoto { apri(a) } else { fonti_collegate(a) });
    c.scheda();
    for (i, x) in servizi().into_iter().enumerate() { c.voce(Voce::di(x.nome).icona(if x.sito.is_some() { "i_google" } else { "i_calendario" }).tocco(move |a| { foglio::apri(a, "servizio"); foglio::metti("quale", i.into()); servizio(a) })); }
    c.mostra(a, "calendari/servizi");
}
fn servizio(a: &Rc<App>) {
    let x = servizi().swap_remove(dato("quale").and_then(|q| q.as_u64()).unwrap_or(0) as usize);
    let mut c = Carta::nuova(&x.nome).indietro(|a| { foglio::apri(a, "calendari"); scegli_servizio(a) });
    c.scheda();
    let accessi: Vec<String> = lista(&a.p.borrow().io["oauth"]).iter().filter_map(|x| x.as_str().map(Into::into)).collect();
    if let Some(chi) = x.sito && accessi.iter().any(|y| y == chi) && !foglio::c_e("a mano") {
        dal_sito::pulsante(&mut c, chi, dal_sito::Che::Calendari, json!({"email": "", "displayName": "", "color": ""}), servizio, |a, avviso| { if let Some(t) = avviso { a.di(&t) } foglio::apri(a, "calendari"); let api = a.api.clone(); a.fai(async move { api.leggi("api/calendars").await }, |a, r| { if let Ok(v) = r { fonti(v) } if qui("calendari") { fonti_collegate(a) } }); fonti_collegate(a) });
        c.tasto("tasto2", "", tr!("Usa l’indirizzo segreto iCal, in sola lettura"), |a| { foglio::scrivi("a mano", "1"); servizio(a) });
        return c.mostra(a, "servizio");
    }
    c.testo(&x.nota);
    if x.sito.is_some() && accessi.is_empty() { c.testo(tr!("Così vedi soltanto gli appuntamenti. Per modificarli serve l’accesso con Google: lo accende chi gestisce questo server, da Impostazioni, Accessi.")); }
    if x.url.is_none() { c.campo("url", if x.tipo == "ics" { tr!("Indirizzo del calendario") } else { tr!("Indirizzo del server") }, if x.tipo == "ics" { "https://…/basic.ics" } else { "https://cloud.example.com" }, ""); if x.tipo == "ics" { c.testo(tr!("Chi ha questo indirizzo legge il calendario: Posta lo tiene cifrato e non lo mostra più.")); } }
    if x.tipo == "caldav" {
        let mia = a.p.borrow().caselle.iter().find(|c| c.email.rsplit('@').next().is_some_and(|d| x.domini.contains(&d.to_lowercase().as_str()))).map(|c| c.email.clone()).unwrap_or_default();
        c.campo("utente", tr!("Nome utente"), "", &mia).segreto("parola", "Password", "");
    }
    c.campo("nome", tr!("Nome (facoltativo)"), &x.nome, "").sbagli();
    c.sotto("tasto", "", if foglio::occupata() { tr!("Mi collego…") } else { tr!("Collega") }, move |a| {
        let ics = x.tipo == "ics";
        let nome = v("nome").trim().to_string();
        let j = json!({"kind": x.tipo, "name": if nome.is_empty() { x.nome.clone() } else { nome }, "url": x.url.map_or_else(|| v("url").trim().to_string(), Into::into), "user": if ics { String::new() } else { v("utente").trim().into() }, "password": if ics { String::new() } else { v("parola") }});
        foglio::manda(a, "POST", "api/calendar-sources".into(), j, servizio, |a, v| { fonti(v); foglio::apri(a, "calendari"); fonti_collegate(a) });
    });
    c.mostra(a, "servizio");
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn i_servizi() {
        for x in servizi() { assert!(x.tipo == "ics" || x.tipo == "caldav"); if let Some(u) = x.url { assert!(u.starts_with("https://") && x.tipo == "caldav", "{}", x.nome) } }
        assert_eq!(grande("è marzo".into()), "È marzo");
        assert_eq!((dove(&json!({"kind": "ics", "host": "example.com", "user": ""})), dove(&json!({"kind": "google", "host": "x", "user": "a@b.c"}))), ("example.com · sola lettura".into(), "a@b.c".into()));
    }
}

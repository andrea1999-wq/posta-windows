//! Writing a message: new, a reply, forwarded, or a draft taken up again. The same steps as web/src/components/Composer.tsx.
//! The fields are in the window (ui/scrivi.slint); the text is in a web view of its own, with `editore.js` as its only script.
use crate::{Finestra, Pronto, Suggerimento, api::{Errore, Esito, q}, app::{App, Fai, con, modello, poi, voce}, carico::{self, Link}, conversazioni::{Persona, Rif, Riga}, destinatari as dest, documento::{self, Modo}, eventi, file, foglio::{self, Carta, lista, s}, stato, temi, tempo};
use regex::Regex;
use serde_json::{Value, json};
use slint::{ComponentHandle, Timer, TimerMode};
use std::{cell::RefCell, collections::HashMap, path::PathBuf, rc::Rc, sync::{Arc, LazyLock, atomic::{AtomicBool, Ordering}}, time::{Duration, Instant}};
use wry::{DragDropEvent, NewWindowResponse, Rect, WebView, WebViewBuilder, dpi::{LogicalPosition, LogicalSize}};

const OGNI: Duration = Duration::from_secs(10);
type Posto = (f32, f32, f32, f32);
#[derive(Clone, Debug, PartialEq)]
struct Nuovo { via: PathBuf, nome: String, peso: u64 }
struct Sale { quanti: usize, peso: u64, fatti: u64, fermo: Arc<AtomicBool> }
/// What the message starts from.
#[derive(Clone, Debug, Default, PartialEq)]
struct Inizio { casella: String, a: String, cc: String, ccn: String, oggetto: String, html: String, risponde: Option<String>, catena: Vec<Value>, bozza: Option<Value>, inoltrato: Option<Value>, risposta_a: Option<Value>, vecchi: Vec<Value>, mancano: Vec<String> }
#[derive(Default)]
struct Stato {
    giro: u64, i: Inizio, /** The text as the page last said it. */ html: String, pronto: bool, inviando: bool, ripresa: bool,
    /** As it was at the start, or at the last draft saved. */ prima: String, /** As it was at the last automatic save. */ salvato: String, ultimo: Option<Instant>,
    /** Its automatic save on the server. */ id: String, nuovi: Vec<Nuovo>, collegati: Vec<Link>, /** In no draft and no message sent. */ orfani: Vec<String>, sale: Option<Sale>, pixel: i32,
    /** Bytes the attachments can weigh in all with each mailbox; an older server doesn't say it. */ limiti: HashMap<String, i64>,
    campo: String, trovati: Vec<Persona>, cerca: u64, attesa: Option<(u64, Box<dyn FnOnce(&Rc<App>)>)>, letture: u64,
}
struct Editore { v: WebView, dove: Posto, si: bool }
thread_local! {
    static S: RefCell<Option<Stato>> = const { RefCell::new(None) };
    static V: RefCell<Option<Editore>> = const { RefCell::new(None) };
    static T: (Timer, Timer) = Default::default();
}
fn st<R>(f: impl FnOnce(&mut Stato) -> R) -> Option<R> { S.with_borrow_mut(|s| s.as_mut().map(f)) }
fn js(t: &str) { V.with_borrow(|v| if let Some(v) = v && let Err(e) = v.v.evaluate_script(t) { eprintln!("editore: {e}") }) }
fn js_testo(t: &str) -> String { Value::from(t).to_string() }
fn a_caso() -> String {
    use ring::rand::SecureRandom;
    let mut b = [0u8; 16]; ring::rand::SystemRandom::new().fill(&mut b).expect("numeri a caso");
    b[6] = b[6] & 15 | 64; b[8] = b[8] & 63 | 128;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

// ---- what a message starts from ----

fn persone(d: &Value, k: &str) -> Vec<Persona> { serde_json::from_value(d[k].clone()).unwrap_or_default() }
fn in_fila(l: &[Persona]) -> String { l.iter().map(dest::intero).collect::<Vec<_>>().join(", ") }
fn a_righe(t: &str) -> String { documento::testo(t).replace("\r\n", "\n").replace('\n', "<br>") }
fn firma_html(f: &str) -> String { if f.trim().is_empty() { String::new() } else { format!("<div data-firma=\"\">-- <br>{}</div>", a_righe(f.trim())) } }
fn firma_di(p: &Value, casella: &str) -> String { p["signatures"][casella].as_str().or_else(|| p["signature"].as_str()).unwrap_or("").into() }
/// The line announcing the pixel applies to that send, not to a resumed draft or a quote.
fn originale(d: &Value) -> String {
    static AVVISO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"<p\b[^>]*\bclass="posta-avviso"[^>]*>[^<]*</p>"#).expect("avviso"));
    match d["html"].as_str() { Some(h) => AVVISO.replace_all(h, "").into_owned(), None => a_righe(s(d, "text")) }
}
fn con_prefisso(p: &str, o: &str) -> String {
    static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*(re|aw|sv|antw|r|rif)\s*:").expect("re"));
    static FWD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*(fwd?|wg|vs|i|inoltro)\s*:").expect("fwd"));
    if if p == "Re" { RE.is_match(o) } else { FWD.is_match(o) } { o.into() } else { format!("{p}: {o}") }
}
fn rif_di(d: &Value) -> Value { json!(serde_json::from_value::<Rif>(d.clone()).unwrap_or_default()) }
fn da_allegare(d: &Value) -> Vec<Value> { lista(&d["attachments"]).into_iter().filter(|a| a["inline"] != true).collect() }
fn risposta(modo: &str, d: &Value, mia: &str, firma: &str) -> Inizio {
    let (mittenti, a0, o) = (persone(d, "from"), persone(d, "to"), s(d, "subject"));
    let mut catena = lista(&d["references"]); if d["messageId"].is_string() { catena.push(d["messageId"].clone()) }
    let quando = tempo::istante(s(d, "date")).map(tempo::intera).unwrap_or_default();
    let mut i = Inizio { casella: s(d, "accountId").into(), catena, ..Default::default() };
    let sopra = format!("<p><br></p>{}", firma_html(firma));
    if modo == "inoltra" {
        let mut t = vec![format!("---------- {} ----------", tr!("Messaggio inoltrato")), format!("{}: {}", tr!("Da"), in_fila(&mittenti)), format!("{}: {quando}", tr!("Data")), format!("{}: {o}", tr!("Oggetto")), format!("{}: {}", tr!("A"), in_fila(&a0))];
        let cc = in_fila(&persone(d, "cc")); if !cc.is_empty() { t.push(format!("Cc: {cc}")) }
        i.oggetto = con_prefisso("Fwd", o); i.inoltrato = Some(rif_di(d)); i.vecchi = da_allegare(d);
        i.html = format!("{sopra}<p>{}</p><div>{}</div>", t.iter().map(|x| documento::testo(x)).collect::<Vec<_>>().join("<br>"), originale(d));
        return i;
    }
    let mio = mittenti.iter().any(|p| p.address.eq_ignore_ascii_case(mia));
    let primi = match persone(d, "replyTo") { l if l.is_empty() => mittenti.clone(), l => l };
    let mut visti = vec![mia.to_lowercase()];
    let mut soli = |l: Vec<Persona>| l.into_iter().filter(|p| { let k = p.address.to_lowercase(); let si = !visti.contains(&k); if si { visti.push(k) } si }).collect::<Vec<_>>();
    // Replying to one's own message: to those it was for.
    let a = if modo == "tutti" { soli(if mio { a0 } else { [primi.clone(), a0].concat() }) } else if mio { a0 } else { primi.clone() };
    if modo == "tutti" { i.cc = dest::scritti(&soli(persone(d, "cc"))) }
    i.a = dest::scritti(if a.is_empty() { &primi } else { &a });
    i.oggetto = con_prefisso("Re", o); i.risponde = d["messageId"].as_str().map(Into::into); i.risposta_a = Some(rif_di(d));
    i.html = format!("{sopra}<p>{}</p><blockquote type=\"cite\">{}</blockquote>", documento::testo(&tr!("{0}, {1} ha scritto:", quando, mittenti.first().map_or_else(|| tr!("qualcuno"), dest::intero))), originale(d));
    i
}
fn da_bozza(d: &Value) -> Inizio {
    let f = |k: &str| dest::scritti(&persone(d, k));
    Inizio { casella: s(d, "accountId").into(), a: f("to"), cc: f("cc"), ccn: f("bcc"), oggetto: s(d, "subject").into(), html: originale(d), risponde: d["inReplyTo"].as_str().map(Into::into), catena: lista(&d["references"]), bozza: Some(rif_di(d)), inoltrato: Some(rif_di(d)), vecchi: da_allegare(d), ..Default::default() }
}
/// What the automatic save had kept. The files chosen then have to be attached again.
fn da_salvataggio(d: &Value) -> Inizio {
    let x = |k: &str| Some(d[k].clone()).filter(Value::is_object);
    Inizio { casella: s(d, "accountId").into(), a: s(d, "to").into(), cc: s(d, "cc").into(), ccn: s(d, "bcc").into(), oggetto: s(d, "subject").into(), html: s(d, "html").into(), risponde: d["inReplyTo"].as_str().map(Into::into), catena: lista(&d["references"]), bozza: x("replaceDraft"), inoltrato: x("forwardFrom"), risposta_a: x("answering"), vecchi: lista(&d["forwardAttachments"]), mancano: lista(&d["files"]).iter().filter_map(|f| f.as_str().map(Into::into)).collect() }
}
/// "mailto:a@b.c?subject=…": plain text, whatever is in it.
fn da_mailto(u: &str, firma: &str) -> Inizio {
    let libero = |t: &str| { let (b, mut o, mut i) = (t.as_bytes(), vec![], 0); while i < b.len() { match (b[i], t.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) { (b'%', Some(x)) => { o.push(x); i += 3 } (x, _) => { o.push(x); i += 1 } } } String::from_utf8_lossy(&o).into_owned() };
    let u = if u.get(..7).is_some_and(|x| x.eq_ignore_ascii_case("mailto:")) { &u[7..] } else { u };
    let (a, resto) = u.split_once('?').unwrap_or((u, ""));
    let mut i = Inizio { a: libero(a), ..Default::default() };
    let mut corpo = String::new();
    for p in resto.split('&') {
        let (k, v) = p.split_once('=').unwrap_or((p, "")); let v = libero(v);
        let riga = || v.split(['\r', '\n']).collect::<Vec<_>>().join(" ");
        match k.to_lowercase().as_str() { "to" => { if !i.a.is_empty() { i.a += ", " } i.a += &riga() } "cc" => i.cc = riga(), "bcc" => i.ccn = riga(), "subject" => i.oggetto = riga(), "body" => corpo = v, _ => {} }
    }
    i.a = i.a.replace(['\r', '\n'], " "); if !i.a.trim().is_empty() { i.a = dest::pulito(&i.a) + ", " }
    i.html = if corpo.is_empty() { "<p><br></p>".into() } else { format!("<p>{}</p>", a_righe(&corpo)) } + &firma_html(firma);
    i
}

// ---- opening ----

pub fn aperto() -> bool { S.with_borrow(|s| s.is_some()) }
/// Another message is being written: it isn't thrown away for a new one.
fn libero(a: &Rc<App>) -> bool {
    if a.f.get_schermata() != "posta" { return false }
    if !aperto() { return true }
    if toccato(a) || st(|s| s.inviando || !s.pronto).unwrap_or(false) { a.di(&tr!("Prima finisci il messaggio che stai scrivendo.")); return false }
    esci(a); true
}
fn preferenze(a: &App) -> Value { a.p.borrow().io["preferences"].clone() }
fn casella_ora(a: &App) -> Option<String> { let p = a.p.borrow(); p.dove.casella.clone().filter(|c| p.caselle.iter().any(|x| x.id == *c)).or_else(|| p.caselle.first().map(|c| c.id.clone())) }
pub fn nuovo(a: &Rc<App>) { if libero(a) { let c = casella_ora(a).unwrap_or_default(); let html = format!("<p><br></p>{}", firma_html(&firma_di(&preferenze(a), &c))); comincia(a, Inizio { casella: c, html, ..Default::default() }, None) } }
pub fn a_chi(a: &Rc<App>, mailto: &str) { if libero(a) { let c = casella_ora(a).unwrap_or_default(); let i = da_mailto(mailto, &firma_di(&preferenze(a), &c)); comincia(a, Inizio { casella: c, ..i }, None) } }
pub fn bozza(a: &Rc<App>, rif: &Rif) { da_messaggio(a, rif.clone(), da_bozza_di) }
fn da_bozza_di(_: &App, d: &Value) -> Inizio { da_bozza(d) }
pub fn rispondi(a: &Rc<App>, id: &str, r: &Riga) {
    // The message open in the conversation, or the last of the row.
    let rif = a.corrente().filter(|c| r.ha(c)).unwrap_or_else(|| r.capo.rif.clone());
    fn fa(a: &App, d: &Value, modo: &str) -> Inizio { let c = s(d, "accountId"); let mia = a.p.borrow().caselle.iter().find(|x| x.id == c).map(|x| x.email.clone()).unwrap_or_default(); risposta(modo, d, &mia, &firma_di(&preferenze(a), c)) }
    da_messaggio(a, rif, match id { "tutti" => |a, d| fa(a, d, "tutti"), "inoltra" => |a, d| fa(a, d, "inoltra"), _ => |a, d| fa(a, d, "rispondi") })
}
fn da_messaggio(a: &Rc<App>, rif: Rif, come: fn(&App, &Value) -> Inizio) {
    if !libero(a) { return }
    let giro = vuoto(a);
    let api = a.api.clone();
    // To quote it the version without outside pictures is needed: they must not end up in the reply.
    a.fai(async move { let mut d = api.leggi(&format!("api/message?{}&remote=0", stato::chiesto(&rif))).await?; crate::app::incorpora(&api, &rif, &mut d).await; Ok(d) }, move |a, r| {
        if st(|s| s.giro) != Some(giro) { return }
        match r { Ok(d) => { let i = come(a, &d); riempi(a, i) } Err(e) => { via(a); a.sbaglio(&e) } }
    });
}
/// At the start: what was being written when the program was closed or the computer stopped.
pub fn riprendi(a: &Rc<App>) {
    let Some(id) = a.dati.leggi().a_meta else { return };
    if aperto() { return }
    let (api, id2) = (a.api.clone(), id.clone());
    a.fai(async move { api.leggi(&format!("api/autosaves/{}", q(&id2))).await }, move |a, r| match r {
        Ok(d) => { if aperto() || a.f.get_schermata() != "posta" { return } comincia(a, da_salvataggio(&d), Some(id)); a.di(&tr!("Ecco il messaggio che stavi scrivendo.")) }
        // Sent or thrown away from elsewhere.
        Err(Errore::Server { stato: 400..=499, .. }) => a.dati.cambia(|i| i.a_meta = None),
        Err(_) => {}
    });
}
fn comincia(a: &Rc<App>, i: Inizio, ripresa: Option<String>) {
    vuoto(a);
    if let Some(id) = ripresa { st(|s| { s.id = id; s.ripresa = true }); }
    riempi(a, i)
}
fn vuoto(a: &Rc<App>) -> u64 {
    thread_local!(static GIRO: std::cell::Cell<u64> = const { std::cell::Cell::new(0) });
    let giro = GIRO.get() + 1; GIRO.set(giro);
    V.set(None);
    S.set(Some(Stato { giro, id: a_caso(), ..Default::default() }));
    let f = &a.f;
    foglio::chiudi(a); f.set_ricerca_aperta(false); f.set_menu_aperto(false);
    for x in [Finestra::set_s_a, Finestra::set_s_cc, Finestra::set_s_ccn, Finestra::set_s_oggetto, Finestra::set_s_stato, Finestra::set_s_peso, Finestra::set_s_da] { x(f, "".into()) }
    f.set_s_titolo(tr!("Nuovo messaggio").into()); f.set_s_altri(false); f.set_s_fermo(true); f.set_s_pronto(false); f.set_s_pixel(0); f.set_s_suggerimenti(modello(vec![])); f.set_s_allegati(modello(vec![]));
    f.set_s_occhio(preferenze(a)["askTracking"] == false);
    f.set_scrivo(true);
    giro
}
fn riempi(a: &Rc<App>, mut i: Inizio) {
    { let p = a.p.borrow(); if !p.caselle.iter().any(|c| c.id == i.casella) { i.casella = p.caselle.first().map(|c| c.id.clone()).unwrap_or_default() } }
    if i.casella.is_empty() { via(a); return a.di(&tr!("Aggiungi una casella di posta per cominciare.")) }
    let f = &a.f;
    f.set_s_a(i.a.as_str().into()); f.set_s_cc(i.cc.as_str().into()); f.set_s_ccn(i.ccn.as_str().into()); f.set_s_oggetto(i.oggetto.as_str().into()); f.set_s_altri(!i.cc.is_empty() || !i.ccn.is_empty());
    titolo(a);
    if !i.mancano.is_empty() { a.di(&tr!("Riallega questi file: {0}", i.mancano.join(", "))) }
    st(|s| { s.html = i.html.clone(); s.i = i });
    di_casella(a); disegna(a);
    // From here the page is made (`segui`); once ready it says so.
    f.set_s_pronto(true);
}
fn titolo(a: &App) { let o = a.f.get_s_oggetto(); a.f.set_s_titolo(if o.trim().is_empty() { tr!("Nuovo messaggio").into() } else { o }) }
fn nome_da(c: &stato::Casella) -> String { let n = c.display_name.trim(); if n.is_empty() { c.email.clone() } else { format!("{n} <{}>", c.email) } }
fn di_casella(a: &Rc<App>) {
    let Some(id) = st(|s| s.i.casella.clone()) else { return };
    let n = a.p.borrow().caselle.iter().find(|c| c.id == id).map(nome_da).unwrap_or_default();
    a.f.set_s_da(n.into());
    if st(|s| s.limiti.contains_key(&id)).unwrap_or(true) { return disegna(a) }
    let (api, id2) = (a.api.clone(), id.clone());
    a.fai(async move { api.leggi(&format!("api/send-limit?accountId={}", q(&id2))).await }, move |a, r| if let Ok(v) = r { st(|s| s.limiti.insert(id, v["files"].as_i64().unwrap_or(-1))); disegna(a) });
}

// ---- the page with the text ----

fn posto(p: Posto) -> Rect { Rect { position: LogicalPosition::new(p.0, p.1).into(), size: LogicalSize::new(p.2.max(1.0), p.3.max(1.0)).into() } }
/// Called at every turn of the window.
pub fn segui(a: &Rc<App>) {
    let f = &a.f;
    let Some((giro, html)) = S.with_borrow(|s| s.as_ref().map(|s| (s.giro, (!s.pronto).then(|| s.html.clone())))) else { return };
    let (si, dove) = (f.get_editor_visibile(), (f.get_editor_x(), f.get_editor_y(), f.get_editor_w(), f.get_editor_h()));
    if V.with_borrow(|v| v.is_none()) {
        let Some(html) = html.filter(|_| si && dove.2 > 10.0) else { return };
        // Until the page answers there is nothing else to do: it's made only once.
        match crea(a, giro, dove, &html) { Ok(v) => V.set(Some(Editore { v, dove, si })), Err(e) => { eprintln!("editore: {e}"); via(a); a.di(&tr!("Qui manca il componente per mostrare le pagine (WebView2 o WebKitGTK).")) } }
        return;
    }
    V.with_borrow_mut(|v| if let Some(v) = v {
        if si && dove != v.dove { let _ = v.v.set_bounds(posto(dove)); v.dove = dove }
        if si != v.si { let _ = v.v.set_visible(si); v.si = si; if !si { let _ = v.v.focus_parent(); } }
    });
    if st(|s| s.pronto && !s.inviando && s.ultimo.is_none_or(|t| t.elapsed() > OGNI)).unwrap_or(false) { st(|s| s.ultimo = Some(Instant::now())); salva_da_solo(a) }
}
fn crea(a: &Rc<App>, giro: u64, dove: Posto, html: &str) -> wry::Result<WebView> {
    let i = a.dati.leggi();
    let t = a.tema();
    let pagina = documento::documento(html, "p{margin:0 0 .35em}", if t.scuro { Modo::Scuro } else { Modo::Chiaro }, false, &t.foglio(), i.scala as f32 / 100.0);
    WebViewBuilder::new().with_bounds(posto(dove)).with_incognito(true).with_devtools(false).with_focused(false).with_hotkeys_zoom(false).with_back_forward_navigation_gestures(false).with_html(pagina)
        .with_initialization_script(include_str!("editore.js"))
        .with_ipc_handler(move |r| { let t = r.into_body(); poi(move |a| arrivato(a, giro, &t)) })
        .with_navigation_handler(|u| u.starts_with("about:") || u.starts_with("data:"))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_download_started_handler(|_, _| false)
        .with_drag_drop_handler(|e| { if let DragDropEvent::Drop { paths, .. } = e { poi(move |a| aggiungi(a, paths)) } true })
        .build_as_child(&a.f.window().window_handle())
}
fn fuoco(a: &App, k: &str) { premuta(); a.f.invoke_s_fuoco(k.into()) }
/// The window was pressed: the keyboard goes back from the page to it. Neither Windows nor X11 do it by themselves.
pub fn premuta() { V.with_borrow(|v| if let Some(v) = v { let _ = v.v.focus_parent(); }) }
fn arrivato(a: &Rc<App>, giro: u64, t: &str) {
    if st(|s| s.giro) != Some(giro) { return }
    let v: Value = serde_json::from_str(t).unwrap_or_default();
    match s(&v, "t") {
        "pronto" => {
            st(|s| { s.html = v["v"].as_str().unwrap_or("").into(); s.pronto = true; s.ultimo = Some(Instant::now()) });
            a.f.set_s_fermo(false);
            let ora = impronta(a); st(|s| { s.salvato = ora.clone(); s.prima = ora });
            if a.f.get_s_a().is_empty() { fuoco(a, "a") } else { nel_testo() }
        }
        "html" => { st(|s| s.html = v["v"].as_str().unwrap_or("").into()); }
        "letto" => { let f = st(|s| { if s.attesa.as_ref().is_none_or(|x| Some(x.0) != v["v"]["n"].as_u64()) { return None } s.html = v["v"]["html"].as_str().unwrap_or("").into(); s.attesa.take() }).flatten(); if let Some((_, f)) = f { f(a) } }
        "tasto" => tocco(a, s(&v, "v"), 0.0, 0.0),
        _ => {}
    }
}
fn nel_testo() { V.with_borrow(|v| if let Some(v) = v { let _ = v.v.focus(); }); js("posta.fuoco()") }
/// Before sending or saving: the text as it is now, down to the last letter.
fn con_testo(f: impl FnOnce(&Rc<App>) + 'static) {
    let Some(n) = st(|s| { s.letture += 1; s.attesa = Some((s.letture, Box::new(f))); s.letture }) else { return };
    js(&format!("posta.leggi({n})"));
    T.with(|t| t.0.start(TimerMode::SingleShot, Duration::from_secs(4), move || con(|a| if st(|s| s.attesa.as_ref().is_some_and(|x| x.0 == n) && s.attesa.take().is_some()).unwrap_or(false) { ferma(a, false); a.di(&tr!("Il testo non risponde: riprova.")) })));
}

// ---- the fields ----

fn campi(a: &App) -> [String; 4] { let f = &a.f; [f.get_s_a(), f.get_s_cc(), f.get_s_ccn(), f.get_s_oggetto()].map(Into::into) }
fn impronta(a: &App) -> String { let c = campi(a).join("\0"); st(|s| format!("{c}\0{}\0{}\0{}\0{}", s.i.casella, s.html, s.i.vecchi.len(), s.nuovi.iter().map(|n| n.nome.as_str()).collect::<Vec<_>>().join("/"))).unwrap_or_default() }
fn toccato(a: &App) -> bool { let ora = impronta(a); st(|s| s.pronto && (s.ripresa || ora != s.prima)).unwrap_or(false) }
fn metti_campo(a: &App, k: &str, t: &str) { match k { "a" => a.f.set_s_a(t.into()), "cc" => a.f.set_s_cc(t.into()), "ccn" => a.f.set_s_ccn(t.into()), _ => {} } }
fn campo(a: &App, k: &str) -> String { let c = campi(a); match k { "a" => c[0].clone(), "cc" => c[1].clone(), _ => c[2].clone() } }
fn senza_suggerimenti(a: &App) { st(|s| { s.cerca += 1; s.trovati.clear() }); a.f.set_s_suggerimenti(modello(vec![])) }
pub fn scritto(a: &Rc<App>, k: &str, t: &str) {
    if k == "oggetto" { return titolo(a) }
    let parola = dest::scrivendo(t);
    if parola.is_empty() { return senza_suggerimenti(a) }
    let Some(giro) = st(|s| { s.campo = k.into(); s.cerca += 1; s.cerca }) else { return };
    T.with(|x| x.1.start(TimerMode::SingleShot, Duration::from_millis(140), move || { let parola = parola.clone(); con(|a| {
        let api = a.api.clone();
        a.fai(async move { api.leggi(&format!("api/recipients?q={}", q(&parola))).await }, move |a, r| {
            if st(|s| s.cerca) != Some(giro) { return }
            // Those already in the field aren't proposed again.
            let gia: Vec<String> = dest::dividi(&campi(a)[..3].join(",")).iter().map(|x| dest::leggi(x).address.to_lowercase()).collect();
            let l: Vec<Persona> = r.ok().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
            let l: Vec<Persona> = l.into_iter().filter(|p| !gia.contains(&p.address.to_lowercase())).take(5).collect();
            a.f.set_s_suggerimenti(modello(l.iter().map(|p| Suggerimento { tipo: "contatto".into(), testo: p.vista().into(), nota: if p.name.trim().is_empty() { "".into() } else { p.address.as_str().into() }, iniziali: temi::iniziali(p.vista()).into(), tinta: temi::tinta_di(&p.address), ..Default::default() }).collect()));
            st(|s| s.trovati = l);
        });
    }) }));
}
pub fn contatto(a: &Rc<App>, indirizzo: &str) {
    let Some((k, p)) = st(|s| (s.campo.clone(), s.trovati.iter().find(|p| p.address == indirizzo).cloned())) else { return };
    let p = p.unwrap_or_else(|| dest::leggi(indirizzo));
    metti_campo(a, &k, &dest::con(&campo(a, &k), &dest::intero(&p)));
    senza_suggerimenti(a); fuoco(a, &k);
}
pub fn togli(a: &Rc<App>, n: usize) {
    let link = st(|s| {
        let (v, x, l) = (s.i.vecchi.len(), s.nuovi.len(), s.collegati.len());
        if n < v { s.i.vecchi.remove(n); None } else if n < v + x { s.nuovi.remove(n - v); None } else if n < v + x + l { let l = s.collegati.remove(n - v - x); s.orfani.retain(|o| *o != l.id); Some(l) } else { if let Some(c) = &s.sale { c.fermo.store(true, Ordering::Relaxed) } None }
    }).flatten();
    if let Some(l) = link { js(&format!("posta.togliLink({})", js_testo(&l.url))); let api = a.api.clone(); a.rt.spawn(async move { carico::togli(&api, &l.id).await }); }
    disegna(a);
}
fn peso(s: &Stato) -> i64 { s.i.vecchi.iter().map(|x| x["size"].as_i64().unwrap_or(0).max(0)).sum::<i64>() + s.nuovi.iter().map(|x| x.peso as i64).sum::<i64>() }
fn limite(s: &Stato) -> Option<i64> { s.limiti.get(&s.i.casella).copied().filter(|m| *m >= 0) }
fn disegna(a: &App) {
    let Some((l, t, troppo)) = st(|s| {
        let p = |nome: String, peso: String, tipo: &str| Pronto { nome: nome.into(), peso: peso.into(), icona: file::icona(tipo).into() };
        let mut l: Vec<Pronto> = s.i.vecchi.iter().map(|x| p(foglio::s(x, "filename").into(), file::peso(x["size"].as_i64().unwrap_or(0)), foglio::s(x, "mimeType"))).collect();
        l.extend(s.nuovi.iter().map(|x| p(x.nome.clone(), file::peso(x.peso as i64), file::tipo(&x.nome))));
        let con_peso = !l.is_empty();
        l.extend(s.collegati.iter().map(|x| Pronto { icona: "i_collega".into(), ..p(format!("{} · {}", x.nome, x.disco), file::peso(x.peso as i64), "") }));
        if let Some(c) = &s.sale { l.push(Pronto { icona: "i_uscita".into(), ..p(if c.quanti == 1 { tr!("Carico il file…") } else { tr!("Carico {0} file…", c.quanti) }, format!("{}%", c.fatti * 100 / c.peso.max(1)), "") }) }
        let (ora, max) = (peso(s), limite(s));
        (l, max.filter(|_| con_peso).map(|m| tr!("{0} su {1} al massimo", file::peso(ora), file::peso(m))).unwrap_or_default(), max.is_some_and(|m| ora > m))
    }) else { return };
    a.f.set_s_allegati(modello(l)); a.f.set_s_peso(t.into()); a.f.set_s_peso_troppo(troppo);
}

// ---- files ----

pub fn aggiungi(a: &Rc<App>, vie: Vec<PathBuf>) {
    if !st(|s| s.pronto && !s.inviando).unwrap_or(false) { return }
    let scelti: Vec<Nuovo> = vie.into_iter().filter_map(|via| { let m = std::fs::metadata(&via).ok().filter(|m| m.is_file())?; Some(Nuovo { nome: via.file_name()?.to_string_lossy().into_owned(), peso: m.len(), via }) }).collect();
    let Some((fuori, max)) = st(|s| {
        let max = limite(s);
        let bene = carico::entrano(&scelti.iter().map(|x| x.peso).collect::<Vec<_>>(), peso(s) as u64, max.map(|m| m as u64));
        let mut fuori = vec![];
        for (x, si) in scelti.into_iter().zip(bene) { if si { s.nuovi.push(x) } else { fuori.push(x) } }
        (fuori, max.unwrap_or(0))
    }) else { return };
    disegna(a);
    if fuori.is_empty() { return }
    let m = file::peso(max);
    let motivo = match fuori.iter().find(|x| x.peso as i64 > max) { Some(x) => tr!("“{0}” pesa {1}: con questa casella gli allegati possono pesare al massimo {2} in tutto.", x.nome, file::peso(x.peso as i64), m), None => tr!("Non c’è più posto per {0}: con questa casella gli allegati possono pesare al massimo {1} in tutto.", fuori.iter().map(|x| format!("“{}”", x.nome)).collect::<Vec<_>>().join(", "), m) };
    let api = a.api.clone();
    a.fai(async move { api.leggi("api/drives").await }, move |a, r| {
        let dischi = lista(&r.unwrap_or_default()["drives"]);
        if !aperto() { return }
        if dischi.is_empty() { return a.di(&format!("{motivo} {}", tr!("Per mandarli con un link collega Google Drive o OneDrive in Impostazioni, Posta."))) }
        foglio::apri(a, "grandi");
        let mut c = Carta::nuova(tr!("File troppo grandi per una mail"));
        c.scheda(); c.testo(motivo).testo(tr!("Posso metterli nel tuo spazio e scrivere il link nel messaggio: chi lo ha può vederli e scaricarli."));
        for d in dischi { let f = fuori.clone(); c.tasto("tasto", "i_uscita", format!("{} · {}", carico::disco(s(&d, "kind")), s(&d, "email")), move |a| { foglio::chiudi(a); carica(a, d.clone(), f.clone()) }); }
        c.sotto("tasto2", "", tr!("Annulla"), foglio::chiudi);
        c.mostra(a, "grandi");
    });
}
fn carica(a: &Rc<App>, disco: Value, l: Vec<Nuovo>) {
    if st(|s| s.sale.is_some()).unwrap_or(true) { return a.di(&tr!("Aspetta che finisca il caricamento di prima.")) }
    let fermo = Arc::new(AtomicBool::new(false));
    let Some(giro) = st(|s| { s.sale = Some(Sale { quanti: l.len(), peso: l.iter().map(|x| x.peso).sum(), fatti: 0, fermo: fermo.clone() }); s.giro }) else { return };
    disegna(a);
    let (api, api2) = (a.api.clone(), a.api.clone());
    a.fai(carico::carica(api, disco, l.into_iter().map(|x| x.via).collect(), fermo, move |k| poi(move |a| if st(|s| s.giro) == Some(giro) { st(|s| if let Some(c) = &mut s.sale { c.fatti = k }); disegna(a) })), move |a, r| {
        // Closed meanwhile: nobody will get these links.
        if st(|s| s.giro) != Some(giro) { if let Ok(l) = r { a.rt.spawn(async move { for x in l { carico::togli(&api2, &x.id).await } }); } return }
        st(|s| s.sale = None);
        match r {
            Ok(l) => { for x in &l { js(&format!("posta.metti({})", js_testo(&format!("<div data-file=\"\"><a href=\"{}\">{}</a> ({}, {})</div>", documento::testo(&x.url), documento::testo(&x.nome), file::peso(x.peso as i64), documento::testo(&x.disco))))) } st(|s| { s.orfani.extend(l.iter().map(|x| x.id.clone())); s.collegati.extend(l) }); }
            Err(e) => a.sbaglio(&e),
        }
        disegna(a);
    });
}

// ---- sending and saving ----

fn comune(a: &App) -> Value {
    let [t, cc, ccn, oggetto] = campi(a);
    st(|s| json!({"accountId": s.i.casella, "to": dest::pulito(&t), "cc": dest::pulito(&cc), "bcc": dest::pulito(&ccn), "subject": oggetto, "html": s.html, "inReplyTo": s.i.risponde, "references": s.i.catena, "replaceDraft": s.i.bozza, "answering": s.i.risposta_a})).unwrap_or_default()
}
/// Which of the attachments already on the server go with it.
fn inoltra(r: &Option<Value>, vecchi: &[Value]) -> Value {
    let Some(r) = r.as_ref().filter(|_| !vecchi.is_empty()) else { return Value::Null };
    let mut o = r.clone();
    o["indices"] = vecchi.iter().filter(|x| !x["part"].is_string()).map(|x| x["index"].clone()).collect();
    o["parts"] = vecchi.iter().filter(|x| x["part"].is_string()).map(|x| x["part"].clone()).collect();
    o
}
fn da_mandare(a: &App) -> (Value, Vec<Nuovo>) {
    let mut c = comune(a);
    let n = st(|s| { c["forwardFrom"] = inoltra(&s.i.inoltrato, &s.i.vecchi); c["autosave"] = s.id.as_str().into(); s.nuovi.clone() }).unwrap_or_default();
    (c, n)
}
async fn modulo(api: Arc<crate::api::Api>, via: &'static str, c: Value, l: Vec<Nuovo>) -> Esito<Value> {
    use reqwest::multipart::{Form, Part};
    let mut f = Form::new().text("payload", c.to_string());
    for x in l {
        let nome = x.nome.clone();
        let b = tokio::task::spawn_blocking(move || std::fs::read(&x.via)).await.map_err(|_| Errore::Irraggiungibile)?.map_err(|e| Errore::Server { testo: tr!("Non riesco a leggere “{0}”: {1}", nome, e), stato: 0, scaduto: false, codice: false })?;
        f = f.part("files", Part::bytes(b).file_name(nome.replace(|c: char| c.is_control(), "_")).mime_str(file::tipo(&nome)).map_err(|_| Errore::Irraggiungibile)?);
    }
    api.modulo(via, f).await
}
fn ferma(a: &App, si: bool) { st(|s| s.inviando = si); a.f.set_s_fermo(si); if !si { a.f.set_s_stato("".into()) } }
/// `quando` None: it leaves after the wait chosen in the settings.
fn invia(a: &Rc<App>, quando: Option<i64>) {
    if !st(|s| s.pronto && !s.inviando).unwrap_or(false) { return }
    let c = campi(a);
    if c[..3].iter().all(|x| dest::pulito(x).is_empty()) { fuoco(a, "a"); return a.di(&tr!("Aggiungi almeno un destinatario")) }
    if let Some(x) = c[..3].iter().find_map(|x| dest::sbagliato(x)) { return a.di(&tr!("Questo indirizzo non va: {0}", x)) }
    if st(|s| s.sale.is_some()).unwrap_or(false) { return a.di(&tr!("Aspetta che finisca il caricamento, o fermalo.")) }
    // With another mailbox chosen, what was fine before may be too much.
    if let Some((ora, max)) = st(|s| limite(s).map(|m| (peso(s), m))).flatten().filter(|x| x.0 > x.1) { return a.di(&tr!("Gli allegati pesano {0}: con questa casella possono pesare al massimo {1} in tutto.", file::peso(ora), file::peso(max))) }
    let domanda = move |a: &Rc<App>| if chiede_pixel(a) { domanda_pixel(a, tr!("No, invia e basta"), move |a, n| parti(a, quando, n)) } else { parti(a, quando, st(|s| s.pixel).unwrap_or(0)) };
    if c[3].trim().is_empty() { a.chiedi(&tr!("Senza oggetto?"), &tr!("Il messaggio non ha un oggetto."), &tr!("Invia lo stesso"), false, domanda) } else { domanda(a) }
}
fn chiede_pixel(a: &App) -> bool { preferenze(a)["askTracking"] != false }
fn domanda_pixel(a: &Rc<App>, no: String, f: impl Fn(&Rc<App>, i32) + 'static) {
    let f = Rc::new(f);
    foglio::apri(a, "pixel di lettura");
    let mut c = Carta::nuova(tr!("Vuoi sapere se viene aperto?"));
    c.scheda();
    for (n, i, t, nota) in [(0, "i_invia", no, tr!("Nessun tracciamento.")), (1, "i_occhio_no", tr!("Sì, nascosto"), tr!("Chi riceve non viene avvisato, ma può scoprirlo.")), (2, "i_occhio", tr!("Sì, con un avviso"), tr!("Una riga in fondo al messaggio lo dice a chi riceve."))] { let f = f.clone(); c.voce(foglio::Voce::di(t).icona(i).nota(nota).tocco(move |a| { foglio::chiudi(a); f(a, n) })); }
    c.testo(tr!("Chi blocca le immagini non risulta. Nell'Unione Europea di regola serve il consenso di chi riceve."));
    c.mostra(a, "pixel di lettura");
}
fn parti(a: &Rc<App>, quando: Option<i64>, pixel: i32) {
    if !st(|s| s.pronto && !s.inviando).unwrap_or(false) { return }
    ferma(a, true); a.f.set_s_stato(tr!("Invio…").into());
    con_testo(move |a| {
        let attesa = preferenze(a)["undoSendSeconds"].as_i64().unwrap_or(10);
        let (mut c, l) = da_mandare(a);
        c["undoSeconds"] = attesa.into(); c["sendAt"] = json!(quando.map(tempo::iso)); c["track"] = (pixel > 0).into(); c["trackNotice"] = (pixel == 2).into();
        let api = a.api.clone();
        let giro = st(|s| s.giro);
        a.fai(modulo(api, "api/send", c, l), move |a, r| {
            if st(|s| s.giro) != giro { return }
            let r = match r { Ok(r) => r, Err(e) => { ferma(a, false); return a.sbaglio(&e) } };
            scarta(a); via(a);
            let coda = &r["queued"];
            if coda.is_object() {
                let id = s(coda, "id").to_string();
                let annulla: Fai = Box::new(move |a: &Rc<App>| a.manda("POST", format!("api/outbox/{}/cancel", q(&id)), Value::Null, |a, v| { a.rinfresca(); match serde_json::from_value::<Rif>(v["draft"].clone()) { Ok(r) if r.uid > 0 => bozza(a, &r), _ => a.di(&tr!("Invio annullato")) } }));
                let programmato = coda["scheduled"] == true;
                let t = tempo::istante(s(coda, "sendAt")).unwrap_or(0);
                // Never more than the chosen wait, even if this computer's clock is behind.
                let resta = if programmato { 9 } else { ((t - chrono::Local::now().timestamp_millis()) / 1000).clamp(1, attesa.max(1)) as u64 };
                a.avvisa_per(&if programmato { tr!("Parte {0}", tempo::torna(t)) } else { tr!("Invio…") }, Some((tr!("Annulla"), annulla)), resta);
            } else { a.di(&r["warning"].as_str().map_or_else(|| tr!("Inviato"), |w| tr!("Inviato. {0}", w))) }
            a.rinfresca();
        });
    });
}
/// Puts it among the drafts; from then on the attachments are in the draft.
fn salva_bozza(a: &Rc<App>, e_chiudi: bool) {
    if !st(|s| s.pronto && !s.inviando).unwrap_or(false) { return }
    ferma(a, true); a.f.set_s_stato(tr!("Salvo…").into());
    con_testo(move |a| {
        let (c, l) = da_mandare(a);
        let (fatta, giro, api) = (impronta(a), st(|s| s.giro), a.api.clone());
        let con_file = st(|s| !s.nuovi.is_empty() || !s.i.vecchi.is_empty()).unwrap_or(false) && !e_chiudi;
        a.fai(async move {
            let r = modulo(api.clone(), "api/drafts", c, l).await?["draft"].clone();
            let d = match serde_json::from_value::<Rif>(r.clone()) { Ok(x) if con_file && x.uid > 0 => Some(api.leggi(&format!("api/message?{}&remote=0", stato::chiesto(&x))).await?), _ => None };
            Ok((r, d))
        }, move |a, r| {
            if st(|s| s.giro) != giro { return }
            ferma(a, false);
            let (r, d) = match r { Ok(r) => r, Err(e) => return a.sbaglio(&e) };
            scarta(a); a.rinfresca();
            if e_chiudi { via(a); return a.di(&tr!("Bozza salvata")) }
            let ferma_li = impronta(a) == fatta;
            st(|s| {
                // The automatic save of before was thrown away: the next is a new one.
                s.id = a_caso(); s.orfani.clear(); s.ripresa = false;
                if r.is_object() { s.i.bozza = Some(r.clone()) }
                if let Some(d) = d { s.i.inoltrato = Some(r); s.i.vecchi = da_allegare(&d); s.nuovi.clear() }
            });
            disegna(a);
            if ferma_li { let ora = impronta(a); st(|s| { s.salvato = ora.clone(); s.prima = ora }); }
            a.di(&tr!("Bozza salvata"));
        });
    });
}
fn salva_da_solo(a: &Rc<App>) {
    let ora = impronta(a);
    let Some(id) = st(|s| (ora != s.salvato && ora != s.prima).then(|| s.id.clone())).flatten() else { return };
    let mut c = comune(a);
    st(|s| { c["forwardFrom"] = json!(s.i.inoltrato); c["forwardAttachments"] = s.i.vecchi.clone().into(); c["files"] = s.nuovi.iter().map(|x| x.nome.clone()).collect() });
    let (api, id2) = (a.api.clone(), id.clone());
    a.fai(async move { api.manda("PUT", &format!("api/autosaves/{}", q(&id2)), c).await }, move |a, r| {
        let ancora = st(|s| s.id == id).unwrap_or(false);
        // Arrived after it was sent or closed: it must not come back.
        if !ancora { if r.is_ok() { let api = a.api.clone(); a.rt.spawn(async move { let _ = api.manda("DELETE", &format!("api/autosaves/{}", q(&id)), Value::Null).await; }); } return }
        if r.is_ok() { st(|s| s.salvato = ora); if a.dati.leggi().a_meta.as_deref() != Some(&id) { a.dati.cambia(|i| i.a_meta = Some(id)) } }
    });
}
fn scarta(a: &App) {
    a.dati.cambia(|i| i.a_meta = None);
    if let Some(id) = st(|s| s.id.clone()) { let api = a.api.clone(); a.rt.spawn(async move { let _ = api.manda("DELETE", &format!("api/autosaves/{}", q(&id)), Value::Null).await; }); }
}
/// Closes, whatever is in it.
fn via(a: &App) {
    if let Some(c) = S.with_borrow_mut(|s| s.take()).and_then(|s| s.sale) { c.fermo.store(true, Ordering::Relaxed) }
    premuta(); V.set(None);
    a.f.set_s_pronto(false); a.f.set_scrivo(false); a.f.invoke_fuoco_elenco();
}
/// Signed out: what was being written stays on the server, in its automatic save, for whoever signs in again.
pub fn lascia(a: &App) { if aperto() { via(a) } }
/// Without keeping it: nobody will get the links, and the files must not stay there for nothing.
fn esci(a: &App) {
    if let Some(l) = st(|s| std::mem::take(&mut s.orfani)).filter(|l| !l.is_empty()) { let api = a.api.clone(); a.rt.spawn(async move { for x in l { carico::togli(&api, &x).await } }); }
    scarta(a); via(a)
}
pub fn chiudi(a: &Rc<App>) {
    if st(|s| s.inviando).unwrap_or(true) { return }
    if !st(|s| s.pronto).unwrap_or(false) { return via(a) }
    con_testo(|a| {
        if !toccato(a) { return esci(a) }
        foglio::apri(a, "salvare");
        let mut c = Carta::nuova(tr!("Salvare la bozza?"));
        c.scheda(); c.testo(tr!("Il messaggio non è stato inviato."));
        c.tasto("tasto", "i_bozze", tr!("Salva bozza"), |a| { foglio::chiudi(a); salva_bozza(a, true) }).tasto("tasto2", "i_scrivi", tr!("Continua a scrivere"), |a| { foglio::chiudi(a); nel_testo() }).tasto("rosso", "i_elimina", tr!("Butta via"), |a| { foglio::chiudi(a); esci(a) });
        c.mostra(a, "salvare");
    });
}
fn piu_tardi(a: &Rc<App>, x: f32, y: f32) {
    let mut l: Vec<_> = tempo::rinvii(chrono::Local::now()).into_iter().map(|(n, t)| crate::VoceSopra { nota: tempo::torna(t).into(), ..voce(&t.to_string(), "i_orologio", n) }).collect();
    l.push(voce("scegli", "i_calendario_ora", tr!("Scegli giorno e ora…")));
    a.apri_menu(x, y, l, |a, id| match id.parse::<i64>() { Ok(t) => invia(a, Some(t)), Err(_) => { foglio::apri(a, "quando"); quando(a) } });
}
fn quando(a: &Rc<App>) {
    let mut c = Carta::nuova(tr!("Programma l'invio"));
    c.scheda(); c.campo("giorno", tr!("Giorno"), "31/12/2027", &eventi::scritto(eventi::oggi() + chrono::Days::new(1))).campo("ora", tr!("Ora"), "9:00", "9:00").sbagli();
    c.sotto("tasto", "i_invia", tr!("Programma"), |a| {
        use chrono::{Datelike, TimeZone};
        let t = eventi::leggi_giorno(&foglio::v("giorno"), eventi::oggi().year()).zip(eventi::leggi_ora(&foglio::v("ora"))).and_then(|(g, h)| chrono::Local.from_local_datetime(&g.and_time(h)).earliest()).map(|t| t.timestamp_millis());
        match t.filter(|t| *t > chrono::Local::now().timestamp_millis()) { Some(t) => { foglio::chiudi(a); invia(a, Some(t)) } None => { foglio::scrivi("errore", tr!("Scegli un momento che deve ancora venire.")); quando(a) } }
    });
    c.mostra(a, "quando");
}
fn collega(a: &Rc<App>) {
    foglio::apri(a, "link");
    fn fatto(a: &Rc<App>) {
        let u = foglio::v("link").trim().to_string();
        if !["https://", "http://", "mailto:"].iter().any(|p| u.len() > p.len() && u.get(..p.len()).is_some_and(|x| x.eq_ignore_ascii_case(p))) { return a.di(&tr!("I link devono iniziare con https://, http:// o mailto:")) }
        foglio::chiudi(a); nel_testo(); js(&format!("posta.stile('link',{})", js_testo(&u)));
    }
    let mut c = Carta::nuova(tr!("Link"));
    c.scheda(); c.campo_invio("link", tr!("Indirizzo del link (https://…)"), "https://…", "", fatto);
    c.sotto("tasto", "", tr!("Aggiungi"), fatto);
    c.mostra(a, "link");
}
pub fn tocco(a: &Rc<App>, che: &str, x: f32, y: f32) {
    if !aperto() { return }
    let (che, resto) = che.split_once(' ').unwrap_or((che, ""));
    match che {
        "chiudi" => chiudi(a),
        "butta" => if !st(|s| s.inviando).unwrap_or(true) { if toccato(a) { a.chiedi(&tr!("Butta via"), &tr!("Buttare questo messaggio?"), &tr!("Butta via"), true, |a| esci(a)) } else { esci(a) } },
        _ if !st(|s| s.pronto && !s.inviando).unwrap_or(false) => {}
        "bozza" => salva_bozza(a, false),
        "invia" => invia(a, None),
        "tardi" => piu_tardi(a, x, y),
        "allega" => a.fai(async { Ok(rfd::AsyncFileDialog::new().pick_files().await.unwrap_or_default().iter().map(|f| f.path().to_path_buf()).collect::<Vec<_>>()) }, |a, r| if let Ok(l) = r { aggiungi(a, l) }),
        "pixel" => domanda_pixel(a, tr!("No, senza pixel"), |a, n| { st(|s| s.pixel = n); a.f.set_s_pixel(n) }),
        "testo" => nel_testo(),
        "link" => collega(a),
        "stile" => if resto == "link" { collega(a) } else { V.with_borrow(|v| if let Some(v) = v { let _ = v.v.focus(); }); js(&format!("posta.stile({})", js_testo(resto))) },
        "da" => {
            let ora = st(|s| s.i.casella.clone()).unwrap_or_default();
            let l: Vec<_> = a.p.borrow().caselle.iter().map(|c| crate::VoceSopra { segno: c.id == ora, ..voce(&c.id, "i_caselle", c.email.clone()) }).collect();
            if l.len() > 1 { a.apri_menu(x, y, l, |a, id| { st(|s| s.i.casella = id.into()); if st(|s| s.i.bozza.is_none()).unwrap_or(false) { js(&format!("posta.firma({})", js_testo(&firma_html(&firma_di(&preferenze(a), id))))) } di_casella(a) }) }
        }
        "avanti" => {
            // The first proposal, if someone is being written; otherwise the next field.
            let primo = st(|s| (s.campo == resto).then(|| s.trovati.first().map(|p| p.address.clone())).flatten()).flatten();
            if let Some(p) = primo && !dest::valido(&dest::scrivendo(&campo(a, resto))) { return contatto(a, &p) }
            let t = campo(a, resto); if !dest::scrivendo(&t).is_empty() { metti_campo(a, resto, &(dest::pulito(&t) + ", ")) }
            senza_suggerimenti(a);
            fuoco(a, match resto { "a" if a.f.get_s_altri() => "cc", "cc" => "ccn", _ => "oggetto" });
        }
        _ => {}
    }
}
/// For the tour of the screens: how many letters the page has said so far.
#[cfg(debug_assertions)]
pub fn prova() -> usize { S.with_borrow(|s| s.as_ref().map_or(0, |s| if s.pronto { s.html.len() } else { 0 })) }

#[cfg(test)]
mod prove {
    use super::*;
    fn d() -> Value {
        json!({"accountId": "1", "folder": "INBOX", "uid": 7, "uidValidity": "9", "subject": "Città", "date": "2026-12-20T10:00:00Z", "messageId": "<x@y>", "references": ["<w@y>"],
            "from": [{"name": "Rossi, Ida", "address": "ida@example.com"}], "to": [{"name": "", "address": "Io@example.com"}, {"name": "", "address": "ugo@example.com"}], "cc": [{"name": "", "address": "ida@example.com"}, {"name": "", "address": "eva@example.com"}],
            "html": "<p>ciao</p><p class=\"posta-avviso\" style=\"x\">pixel</p>", "attachments": [{"index": 0, "filename": "a.pdf", "size": 5}, {"index": 1, "inline": true}, {"index": 2, "part": "1.2", "filename": "b"}]})
    }
    #[test]
    fn risposte() {
        let r = risposta("rispondi", &d(), "io@example.com", "Ada <3");
        assert_eq!((r.a.as_str(), r.cc.as_str(), r.oggetto.as_str()), ("\"Rossi, Ida\" <ida@example.com>, ", "", "Re: Città"));
        assert_eq!((r.risponde.as_deref(), r.catena.len(), r.risposta_a.as_ref().unwrap()["uid"].as_i64()), (Some("<x@y>"), 2, Some(7)));
        assert!(r.html.contains("<div data-firma=\"\">-- <br>Ada &lt;3</div>") && r.html.contains("<blockquote type=\"cite\"><p>ciao</p></blockquote>") && !r.html.contains("posta-avviso") && r.vecchi.is_empty());
        let t = risposta("tutti", &d(), "io@example.com", "");
        assert_eq!((t.a.as_str(), t.cc.as_str()), ("\"Rossi, Ida\" <ida@example.com>, ugo@example.com, ", "eva@example.com, "));
        // One's own message: to those it was for.
        assert_eq!(risposta("rispondi", &d(), "IDA@example.com", "").a, "Io@example.com, ugo@example.com, ");
    }
    #[test]
    fn inoltri() {
        let i = risposta("inoltra", &d(), "io@example.com", "");
        assert_eq!((i.a.as_str(), i.oggetto.as_str(), i.vecchi.len(), i.risposta_a.is_none()), ("", "Fwd: Città", 2, true));
        assert!(i.html.contains("&quot;Rossi, Ida&quot; &lt;ida@example.com&gt;"));
        let f = inoltra(&i.inoltrato, &i.vecchi);
        assert_eq!((&f["indices"], &f["parts"], f["uid"].as_i64()), (&json!([0]), &json!(["1.2"]), Some(7)));
        assert!(inoltra(&i.inoltrato, &[]).is_null() && inoltra(&None, &i.vecchi).is_null());
        assert_eq!((con_prefisso("Re", "RE: x"), con_prefisso("Re", "Rif : x"), con_prefisso("Re", "Fwd: x"), con_prefisso("Fwd", "I: x")), ("RE: x".into(), "Rif : x".into(), "Re: Fwd: x".into(), "I: x".into()));
    }
    #[test]
    fn bozze_e_salvataggi() {
        let b = da_bozza(&d()); assert_eq!((b.bozza == b.inoltrato, b.vecchi.len(), b.html.as_str()), (true, 2, "<p>ciao</p>"));
        let s = da_salvataggio(&json!({"accountId": "1", "to": "a@b.c", "html": "<p>x</p>", "forwardFrom": null, "replaceDraft": {"uid": 3}, "files": ["foto.png"]}));
        assert_eq!((s.a.as_str(), s.inoltrato.is_none(), s.bozza.is_some(), s.mancano), ("a@b.c", true, true, vec!["foto.png".to_string()]));
    }
    #[test]
    fn indirizzi_mailto() {
        let m = da_mailto("MAILTO:a@b.c,d%40e.f?subject=Citt%C3%A0+x%0D%0ABcc:%20z@z&body=uno%0Adue%3Cb%3E&cc=g@h.i&attach=/etc/passwd", "");
        assert_eq!((m.a.as_str(), m.cc.as_str(), m.html.as_str()), ("a@b.c, d@e.f, ", "g@h.i", "<p>uno<br>due&lt;b&gt;</p>"));
        assert!(m.oggetto.starts_with("Città+x") && !m.oggetto.contains(['\r', '\n']) && m.ccn.is_empty());
        assert_eq!(da_mailto("100%", "").a, "100%, ");
    }
    #[test]
    fn firme() {
        let p = json!({"signature": "tutte", "signatures": {"2": "sua", "3": ""}});
        assert_eq!((firma_di(&p, "1"), firma_di(&p, "2"), firma_di(&p, "3")), ("tutte".into(), "sua".into(), String::new()));
        assert_eq!(firma_html(" \n"), "");
        let (x, y) = (a_caso(), a_caso()); assert!(x != y && x.len() == 36 && x.as_bytes()[14] == b'4');
    }
}

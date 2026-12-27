//! The window and what happens in it. Everything here runs on the window's thread; the network runs elsewhere and comes back
//! with `fai`. The rules on the mail are in `stato.rs`, without windows.
use crate::{Allegato, Avviso, C, Finestra, I, Nota, RigaElenco, Suggerimento, T, VoceCartella, VoceFilo, VoceSopra, api::{Api, Corpo, Errore, Esito, q}, conversazioni::{Persona, Riga, Rif, partecipanti}, dati::Dati, documento::{self, Modo}, file, filtri::{self, Filtro}, lingua, pagina::Pagina, rete, scorta::{self, Scorta}, stato::{self, Dove, Posta}, tempo, temi};
use serde_json::{Value, json};
use slint::{Color, ComponentHandle, Image, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::{cell::{Cell, OnceCell, RefCell}, collections::{HashMap, HashSet}, future::Future, rc::Rc, sync::Arc, time::{Duration, Instant}};

pub type Fai = Box<dyn FnOnce(&Rc<App>)>;
type Scelta = Box<dyn FnOnce(&Rc<App>, &str)>;
pub struct App {
    pub f: Finestra,
    pub api: Arc<Api>, pub dati: Arc<Dati>, pub scorta: Arc<Scorta>, pub rt: tokio::runtime::Runtime,
    pub p: RefCell<Posta>,
    righe: RefCell<Vec<Riga>>, modello: Rc<VecModel<RigaElenco>>, segnate: RefCell<HashSet<Rif>>,
    carica: Cell<bool>, rileggere: Cell<bool>, chiuse: RefCell<HashMap<String, bool>>,
    pub aperta: RefCell<Option<Riga>>, pub letto: RefCell<Option<Value>>, bianco: Cell<bool>, controllo: RefCell<HashMap<Rif, Value>>,
    pub pagina: Pagina, foto: RefCell<HashMap<String, Option<Image>>>, porte: Arc<tokio::sync::Semaphore>,
    menu: RefCell<Option<Scelta>>, domanda: RefCell<Option<Fai>>, avviso: RefCell<Option<Fai>>, timer_avviso: Timer, timer_cerca: Timer, ricerca: Cell<u64>,
    certificato: RefCell<Option<(String, String)>>, mossa: Cell<Option<Instant>>,
}
thread_local!(static APP: OnceCell<Rc<App>> = const { OnceCell::new() });
/// Whether the message left halfway has already been looked for, since the last sign-in.
thread_local!(static RIPRESO: Cell<bool> = const { Cell::new(false) });
/// From wherever: on the window's thread, as soon as possible.
pub fn poi(f: impl FnOnce(&Rc<App>) + Send + 'static) { let _ = slint::invoke_from_event_loop(move || con(f)); }
pub fn con(f: impl FnOnce(&Rc<App>)) { if let Some(a) = APP.with(|a| a.get().cloned()) { f(&a) } }
fn testo(s: &str) -> SharedString { s.into() }
pub fn modello<T: Clone + 'static>(l: Vec<T>) -> ModelRc<T> { ModelRc::new(VecModel::from(l)) }
const NIENTE: Color = Color::from_argb_encoded(0);

impl App {
    pub fn nuova(dati: Arc<Dati>) -> Result<Rc<App>, Box<dyn std::error::Error>> {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(3).enable_all().build()?;
        let i = dati.leggi();
        lingua::usa(i.lingua.as_deref());
        let f = Finestra::new()?;
        let scorta = Arc::new(Scorta::nuova(dati.dir.join("scorta"), dati.chiave_scorta()));
        let modello = Rc::new(VecModel::default());
        f.set_righe(modello.clone().into());
        f.set_menu_largo(i.menu_largo); f.set_elenco_largo(i.elenco_largo);
        f.window().set_size(slint::LogicalSize::new(i.finestra.0 as f32, i.finestra.1 as f32));
        f.global::<I>().on_di(|n| temi::icona(&n));
        f.global::<T>().on_traduci(|k, _| lingua::componi(&k, &[]).into());
        let a = Rc::new(App { f, api: Arc::new(Api::nuova(dati.clone())), dati, scorta, rt, p: Default::default(), righe: Default::default(), modello, segnate: Default::default(), carica: Cell::new(false), rileggere: Cell::new(false), chiuse: Default::default(), aperta: Default::default(), letto: Default::default(), bianco: Cell::new(false), controllo: Default::default(), pagina: Pagina::default(), foto: Default::default(), porte: Arc::new(tokio::sync::Semaphore::new(4)), menu: Default::default(), domanda: Default::default(), avviso: Default::default(), timer_avviso: Timer::default(), timer_cerca: Timer::default(), ricerca: Cell::new(0), certificato: Default::default(), mossa: Cell::new(None) });
        APP.with(|x| { let _ = x.set(a.clone()); });
        a.colori();
        a.collega();
        Ok(a)
    }
    /// Off the window's thread, then back on it.
    pub fn fai<T: Send + 'static>(&self, via: impl Future<Output = Esito<T>> + Send + 'static, dopo: impl FnOnce(&Rc<App>, Esito<T>) + Send + 'static) {
        self.rt.spawn(async move { let r = via.await; poi(move |a| { if matches!(r, Err(Errore::Uscito)) { a.uscito() } dopo(a, r) }) });
    }
    /// A request whose answer isn't looked at closely: only what went wrong is said.
    pub fn manda(&self, metodo: &'static str, via: String, v: Value, dopo: impl FnOnce(&Rc<App>, Value) + Send + 'static) {
        let api = self.api.clone();
        self.fai(async move { api.manda(metodo, &via, v).await }, |a, r| match r { Ok(v) => dopo(a, v), Err(e) => a.sbaglio(&e) });
    }
    pub fn sbaglio(&self, e: &Errore) { if *e != Errore::Uscito { self.di(&e.spiega()) } }
    pub fn di(&self, t: &str) { self.avvisa(t, None) }
    pub fn avvisa(&self, t: &str, azione: Option<(String, Fai)>) { let s = if azione.is_some() { 9 } else { 5 }; self.avvisa_per(t, azione, s) }
    pub fn avvisa_per(&self, t: &str, azione: Option<(String, Fai)>, durata: u64) {
        let (nome, fai) = match azione { Some((n, f)) => (n, Some(f)), None => (String::new(), None) };
        *self.avviso.borrow_mut() = fai;
        self.f.set_avviso(Avviso { testo: t.into(), azione: nome.into() });
        self.f.set_avviso_aperto(true);
        self.timer_avviso.start(TimerMode::SingleShot, Duration::from_secs(durata), || con(|a| a.f.set_avviso_aperto(false)));
    }
    pub fn chiedi(&self, titolo: &str, spiega: &str, si: &str, rossa: bool, fai: impl FnOnce(&Rc<App>) + 'static) {
        *self.domanda.borrow_mut() = Some(Box::new(fai));
        self.f.set_domanda(titolo.into()); self.f.set_domanda_testo(spiega.into()); self.f.set_domanda_si(si.into()); self.f.set_domanda_rossa(rossa); self.f.set_domanda_aperta(true);
    }
    pub fn apri_menu(&self, x: f32, y: f32, voci: Vec<VoceSopra>, scelta: impl FnOnce(&Rc<App>, &str) + 'static) {
        if voci.is_empty() { return }
        *self.menu.borrow_mut() = Some(Box::new(scelta));
        self.f.set_menu(modello(voci)); self.f.set_menu_x(x); self.f.set_menu_y(y); self.f.set_menu_aperto(true);
    }

    // ---- look ----
    pub fn tema(&self) -> &'static temi::Tema { let s = self.f.get_pc_scuro(); temi::tema(&self.dati.leggi().tema, s) }
    pub fn colori(&self) { let i = self.dati.leggi(); self.tema().applica(&self.f, &i.tinta); self.barra(); if self.aperta.borrow().is_some() { self.disegna_testo() } }
    /// What the user chose in Posta, on any device, applies here too.
    fn segui(self: &Rc<Self>) {
        let (tema, tinta, l) = { let p = self.p.borrow(); let s = |k: &str| p.preferenza(k).as_str().map(String::from); (s("theme").unwrap_or("system".into()), s("accent").unwrap_or("blue".into()), s("language")) };
        let i = self.dati.leggi();
        if (&i.tema, &i.tinta, &i.lingua) == (&tema, &tinta, &l) { return }
        self.dati.cambia(|i| { i.tema = tema; i.tinta = tinta; i.lingua = l.clone() });
        if lingua::usa(l.as_deref()) { let t = self.f.global::<T>(); t.set_lingua(t.get_lingua() + 1); self.disegna(); crate::altro::rileggi(self) }
        self.colori();
    }

    // ---- signing in ----
    pub fn comincia(self: &Rc<Self>) {
        let i = self.dati.leggi();
        if i.url().is_none() { self.f.set_schermata("collega".into()); return }
        if self.dati.accesso().is_none() { self.f.set_schermata("accesso".into()); return }
        self.f.set_schermata("posta".into());
        self.f.invoke_fuoco_elenco();
        self.dal_disco();
        self.io();
        self.leggi(true, false);
    }
    /// As it was last time, while the server answers.
    fn dal_disco(self: &Rc<Self>) {
        let l = |k: &str| self.scorta.leggi(k, 30 * scorta::GIORNO).and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        if let Some(v) = l("io") { self.p.borrow_mut().io = v; self.segui() }
        if let Some(v) = l("caselle") { self.metti_caselle(&v) }
        if let Some(v) = l("cartelle") { self.metti_cartelle(&v) }
    }
    fn uscito(self: &Rc<Self>) {
        if self.f.get_schermata() != "posta" { return }
        self.svuota();
        self.f.set_schermata("accesso".into());
    }
    pub fn svuota(self: &Rc<Self>) { crate::scrivi::lascia(self); crate::altro::chiudi(self); RIPRESO.set(false); self.scorta.svuota(); *self.p.borrow_mut() = Posta::default(); self.chiudi_lettura(); self.foto.borrow_mut().clear(); self.modello.set_vec(vec![]); self.f.set_cartelle(modello(vec![])); }
    fn io(self: &Rc<Self>) {
        let api = self.api.clone();
        let s = self.scorta.clone();
        self.fai(async move { let g = s.giro(); let v = api.leggi("api/me").await?; s.scrivi("io", v.to_string().as_bytes(), g); Ok(v) }, |a, r| match r {
            Ok(v) => { a.f.set_nome_utente(v["name"].as_str().unwrap_or("").into()); a.p.borrow_mut().io = v; a.segui(); a.cartelle() }
            Err(e) => a.sbaglio(&e),
        });
    }
    pub fn cartelle(self: &Rc<Self>) {
        let (api, s) = (self.api.clone(), self.scorta.clone());
        self.fai(async move { let g = s.giro(); let (c, f) = tokio::try_join!(api.leggi("api/accounts"), api.leggi("api/folders"))?; s.scrivi("caselle", c.to_string().as_bytes(), g); s.scrivi("cartelle", f.to_string().as_bytes(), g); Ok((c, f)) }, |a, r| if let Ok((c, f)) = r { a.metti_caselle(&c); a.metti_cartelle(&f); a.disegna(); if !RIPRESO.replace(true) { crate::scrivi::riprendi(a) } });
        for (via, quale) in [("api/outbox", 0), ("api/topics", 1), ("api/starred/unread", 2), ("api/searches", 3)] {
            let api = self.api.clone();
            self.fai(async move { api.leggi(via).await }, move |a, r| if let Ok(v) = r {
                { let mut p = a.p.borrow_mut(); let l = |v: &Value| v.as_array().cloned().unwrap_or_default();
                  match quale { 0 => p.uscita = l(&v), 1 => p.argomenti = if v["on"] == true { l(&v["topics"]) } else { vec![] }, 2 => p.stelle = v["unread"].as_i64().unwrap_or(0), _ => p.ricerche = l(&v).iter().filter_map(|x| x.as_str().map(Into::into)).collect() } }
                if quale < 3 { a.disegna_cartelle() }
            });
        }
    }
    fn metti_caselle(&self, v: &Value) {
        let mut l: Vec<stato::Casella> = serde_json::from_value(v.clone()).unwrap_or_default();
        let mut p = self.p.borrow_mut();
        for c in &mut l { if let Some(x) = p.caselle.iter_mut().find(|x| x.id == c.id) { c.cartelle = std::mem::take(&mut x.cartelle) } }
        p.caselle = l;
    }
    fn metti_cartelle(&self, v: &Value) {
        { let mut p = self.p.borrow_mut();
          for x in v.as_array().into_iter().flatten() { if let Some(c) = p.caselle.iter_mut().find(|c| x["accountId"] == c.id) { c.cartelle = serde_json::from_value(x["folders"].clone()).unwrap_or_default(); c.errore = x["error"].as_str().map(Into::into) } } }
        self.disegna_cartelle();
    }
    fn disegna_cartelle(&self) {
        let p = self.p.borrow();
        let (d, molte) = (&p.dove, p.caselle.len() > 1);
        let mut l = vec![];
        let voce = |icona: &str, nome: String, numero: i64, casella: &str, cartella: &str| VoceCartella { tipo: "posta".into(), id: casella.into(), cartella: cartella.into(), icona: icona.into(), nome: nome.into(), numero: numero as i32, scelta: d.casella.as_deref().unwrap_or("") == casella && d.cartella == cartella, aperta: true, ..Default::default() };
        if molte { l.push(voce("i_tutte", tr!("Tutte le caselle"), p.da_leggere(), "", "INBOX")) }
        if !p.caselle.is_empty() { l.push(voce(if p.stelle > 0 { "i_stella_piena" } else { "i_stella" }, tr!("Contrassegnate"), p.stelle, "", stato::STELLE)) }
        if molte {
            l.push(voce("i_invia", tr!("Tutti gli inviati"), 0, "", stato::INVIATI)); l.push(voce("i_bozze", tr!("Tutte le bozze"), 0, "", stato::BOZZE));
            l.push(voce("i_spam", tr!("Tutto lo spam"), p.caselle.iter().filter_map(|c| c.per_uso("junk")).map(|f| f.da_leggere()).sum(), "", stato::SPAM)); l.push(voce("i_elimina", tr!("Tutto il cestino"), 0, "", stato::CESTINO));
        }
        let altra = |icona: &str, nome: String, tipo: &str| VoceCartella { tipo: tipo.into(), icona: icona.into(), nome: nome.into(), aperta: true, ..Default::default() };
        l.push(altra("i_calendario", tr!("Calendario"), "calendario"));
        if !p.caselle.is_empty() { l.push(altra("i_iscrizioni", tr!("Iscrizioni"), "iscrizioni")); l.push(altra("i_pixel", tr!("Pixel di lettura"), "pixel")) }
        if !p.uscita.is_empty() { l.push(VoceCartella { numero: p.uscita.len() as i32, rosso: p.uscita.iter().any(|x| x["state"] == "failed"), ..altra("i_orologio", tr!("Posta in uscita"), "uscita") }) }
        let chiuse = self.chiuse.borrow();
        let titolo = |id: &str, nome: &str, numero: i64, tinta: Color, aperta: bool| VoceCartella { tipo: "titolo".into(), id: id.into(), nome: nome.into(), numero: numero as i32, tinta, aperta, ..Default::default() };
        let temi_visti: Vec<&Value> = p.argomenti.iter().filter(|t| t["hidden"] != true).collect();
        if !temi_visti.is_empty() {
            let aperta = *chiuse.get(stato::ARGOMENTO).unwrap_or(&true);
            l.push(titolo(stato::ARGOMENTO, &tr!("Categorie"), 0, self.f.global::<C>().get_giornale(), aperta));
            if aperta { for t in temi_visti { l.push(voce("i_categorie", t["name"].as_str().unwrap_or("").into(), t["unread"].as_i64().unwrap_or(0), "", &format!("{}{}", stato::ARGOMENTO, t["id"].as_str().unwrap_or("")))) } }
        }
        for c in &p.caselle {
            let aperta = *chiuse.get(&c.id).unwrap_or(&(!molte || d.casella.as_ref() == Some(&c.id)));
            l.push(titolo(&c.id, c.vista(), c.per_uso("inbox").map_or(0, |f| f.da_leggere()), temi::da_testo(&c.color), aperta));
            if let Some(e) = &c.errore { l.push(VoceCartella { tipo: "errore".into(), nome: e.into(), ..Default::default() }) }
            if aperta { for f in c.ordinate() { l.push(VoceCartella { rientro: if f.uso().is_empty() { f.dentro() as i32 } else { 0 }, ..voce(icona_uso(f.uso()), f.nome(), f.da_leggere(), &c.id, &f.path) }) } }
        }
        drop(chiuse);
        self.f.set_cartelle(modello(l));
        let n = p.da_leggere();
        self.f.set_titolo(self.nome_elenco(&p).into());
        self.f.set_molte(molte && d.casella.is_none());
        crate::vassoio::numero(n);
    }
    fn nome_elenco(&self, p: &Posta) -> String {
        let d = &p.dove;
        if let Some(c) = d.casella.as_ref().and_then(|c| p.caselle.iter().find(|x| x.id == *c)) { return c.cartelle.iter().find(|f| f.path == d.cartella).map_or_else(|| c.vista().into(), |f| f.nome()) }
        match d.cartella.as_str() { stato::STELLE => tr!("Contrassegnate"), stato::INVIATI => tr!("Tutti gli inviati"), stato::SPAM => tr!("Tutto lo spam"), stato::BOZZE => tr!("Tutte le bozze"), stato::CESTINO => tr!("Tutto il cestino"),
            c => match c.strip_prefix(stato::ARGOMENTO) { Some(id) => p.argomenti.iter().find(|t| t["id"] == id).and_then(|t| t["name"].as_str()).unwrap_or("").into(), None => tr!("Posta in arrivo") } }
    }

    // ---- list ----
    pub fn vai(self: &Rc<Self>, d: Dove) {
        self.p.borrow_mut().vai(d);
        self.segnate.borrow_mut().clear();
        self.carica.set(false); self.rileggere.set(false);
        self.modello.set_vec(vec![]);
        self.disegna();
        self.leggi(true, false);
    }
    /// The first page: from the disk, then what the server remembers (`svelta`), then the real one.
    pub fn leggi(self: &Rc<Self>, svelta: bool, fresco: bool) {
        if self.carica.get() { self.rileggere.set(true); return }
        self.carica.set(true);
        let (d, giro, vuoto) = { let p = self.p.borrow(); (p.dove.clone(), p.giro, p.messaggi.is_empty()) };
        self.f.set_carica(vuoto || fresco);
        let chiave = format!("elenco {}", d.chiesta(None, false, false, true));
        if vuoto && let Some(p) = self.scorta.leggi(&chiave, 7 * scorta::GIORNO).and_then(|b| serde_json::from_slice::<stato::Pagina>(&b).ok()) { self.arriva(&d, giro, stato::Pagina { stale: true, ..p }) }
        let (api, s) = (self.api.clone(), self.scorta.clone());
        let (via, vera) = (d.chiesta(None, svelta, fresco, !vuoto), d.chiesta(None, false, false, false));
        self.rt.spawn(async move {
            let mut r = pagina(&api, &via).await;
            let presto = matches!(&r, Ok(p) if p.stale);
            if presto { let (d2, p) = (d.clone(), r.as_ref().ok().cloned().unwrap_or_default()); poi(move |a| a.arriva(&d2, giro, p)); r = pagina(&api, &vera).await }
            if let Ok(p) = &r && !p.stale && let Ok(b) = serde_json::to_vec(p) { s.scrivi(&chiave, &b, s.giro()) }
            poi(move |a| {
                if a.p.borrow().dove != d { return }
                a.carica.set(false); a.f.set_carica(false);
                match r { Ok(p) => { let mancano = !p.pending.is_empty() && !d.cerca.is_empty(); if let Some(e) = p.errors.first().and_then(|e| e["error"].as_str()) { a.di(e) } a.arriva(&d, giro, p); if mancano { a.ancora() } }
                    Err(Errore::Uscito) => a.uscito(), Err(e) => { a.p.borrow_mut().arrivata = true; a.disegna(); a.avvisa(&e.spiega(), Some((tr!("Riprova"), Box::new(|a| a.leggi(false, false))))) } }
                if a.rileggere.replace(false) { a.leggi(false, false) }
            });
        });
    }
    fn arriva(self: &Rc<Self>, d: &Dove, giro: u64, x: stato::Pagina) {
        { let mut p = self.p.borrow_mut(); if p.dove != *d { return } if p.giro != giro { drop(p); self.rileggere.set(true); return } p.prima_pagina(x) }
        self.disegna();
    }
    fn ancora(self: &Rc<Self>) {
        if self.carica.get() { return }
        let (d, c) = { let p = self.p.borrow(); let Some(c) = p.cursore.clone() else { return }; (p.dove.clone(), c) };
        self.carica.set(true); self.f.set_carica(true);
        let (api, via) = (self.api.clone(), d.chiesta(Some(&c), false, false, false));
        self.fai(async move { pagina(&api, &via).await }, move |a, r| {
            if a.p.borrow().dove != d { return }
            a.carica.set(false); a.f.set_carica(false);
            match r { Ok(p) => { let mancano = !p.pending.is_empty(); a.p.borrow_mut().altra_pagina(p); a.disegna(); if mancano || a.righe.borrow().len() < 15 { a.ancora() } } Err(e) => a.sbaglio(&e) }
            if a.rileggere.replace(false) { a.leggi(false, false) }
        });
    }
    pub fn disegna(self: &Rc<Self>) {
        let righe = self.p.borrow().righe();
        let (nuove, foto) = {
            let (p, segnate, aperta) = (self.p.borrow(), self.segnate.borrow(), self.aperta.borrow());
            let ora = chrono::Local::now();
            let mie = matches!(p.dove.uso(&p), "sent" | "drafts");
            let con_foto = p.preferenza("contactPhotos") != false;
            let mut foto = vec![];
            let l: Vec<RigaElenco> = righe.iter().map(|r| {
                let m = &r.capo;
                let chi = if mie { m.to.first() } else { r.filo.last().and_then(|m| m.from.first()).or(m.from.first()) };
                let (indirizzo, vista) = chi.map_or(("", String::new()), |c| (c.address.as_str(), c.vista().to_string()));
                let nome = if mie { let a = m.to.iter().map(|x| x.vista()).collect::<Vec<_>>().join(", "); tr!("A: {0}", if a.is_empty() { tr!("(nessun destinatario)") } else { a }) } else { let x = partecipanti(&r.filo, |i| p.mio(i)); if x.is_empty() { tr!("(mittente sconosciuto)") } else { x } };
                let immagine = if con_foto { chi.and_then(|c| self.foto_di(c, &mut foto)) } else { None };
                RigaElenco { chiave: format!("{:?}", m.rif).into(), chi: nome.into(), oggetto: if m.subject.trim().is_empty() { tr!("(senza oggetto)").into() } else { testo(&m.subject) }, anteprima: testo(&m.snippet),
                    data: tempo::breve(m.snoozed_until.as_deref().and_then(tempo::istante).or_else(|| tempo::istante(&m.date)).unwrap_or(m.arrived), ora).into(), quanti: r.filo.len() as i32, letta: r.letta(), stella: r.stella(), risposta: r.risposta(), allegati: r.allegati(), bozza: m.draft, sospetta: m.spam.as_ref().is_some_and(|s| !s.is_empty()),
                    iniziali: temi::iniziali(&vista).into(), tinta: temi::tinta_di(indirizzo), foto: immagine.unwrap_or_default(), casella: p.caselle.iter().find(|c| c.id == m.rif.account_id).map_or(NIENTE, |c| temi::da_testo(&c.color)), scelta: aperta.as_ref().is_some_and(|a| r.ha(&a.capo.rif)), segnata: segnate.contains(&m.rif) }
            }).collect();
            let vuoto = if !p.arrivata { String::new() } else if !p.dove.cerca.is_empty() { tr!("Nessun messaggio trovato") } else if p.dove.non_letti { tr!("Hai letto tutto") } else { tr!("Nessun messaggio") };
            self.f.set_vuoto(vuoto.into()); self.f.set_altre(p.cursore.is_some()); self.f.set_non_letti(p.dove.non_letti); self.f.set_segnate(segnate.len() as i32);
            (l, foto)
        };
        *self.righe.borrow_mut() = righe;
        aggiorna(&self.modello, nuove);
        self.disegna_cartelle();
        for (e, v) in foto { self.chiedi_foto(e, v) }
    }
    /// The picture if it's here; otherwise it goes among those to ask for.
    fn foto_di(&self, c: &Persona, chieste: &mut Vec<(String, Option<String>)>) -> Option<Image> {
        if c.address.is_empty() || c.photo.as_deref() == Some("") { return None }
        let k = format!("{} {}", c.address.to_lowercase(), c.photo.as_deref().unwrap_or(""));
        if let Some(x) = self.foto.borrow().get(&k) { return x.clone() }
        self.foto.borrow_mut().insert(k, None);
        chieste.push((c.address.clone(), c.photo.clone()));
        None
    }
    fn chiedi_foto(&self, indirizzo: String, versione: Option<String>) {
        let (api, s, porte) = (self.api.clone(), self.scorta.clone(), self.porte.clone());
        self.rt.spawn(async move {
            let k = format!("{} {}", indirizzo.to_lowercase(), versione.as_deref().unwrap_or(""));
            // Without a version one can't know whether it's still the same one.
            let vale = if versione.is_some() { 30 * scorta::GIORNO } else { scorta::GIORNO };
            let nome = format!("foto {k}");
            let b = match s.leggi(&nome, vale) { Some(b) => b, None => {
                let Ok(_p) = porte.acquire().await else { return };
                let g = s.giro();
                let Ok(b) = api.byte(&format!("api/avatar?email={}{}", q(&indirizzo), versione.map(|v| format!("&v={}", q(&v))).unwrap_or_default())).await else { return };
                s.scrivi(&nome, &b, g); b
            } };
            poi(move |a| { let Ok(i) = Image::load_from_data(&b, None) else { return }; a.foto.borrow_mut().insert(k, Some(i.clone())); a.metti_foto(&indirizzo.to_lowercase(), i) });
        });
    }
    /// Only the rows of that sender are drawn again.
    fn metti_foto(&self, indirizzo: &str, i: Image) {
        let p = self.p.borrow();
        let mie = matches!(p.dove.uso(&p), "sent" | "drafts");
        for (n, r) in self.righe.borrow().iter().enumerate() {
            let chi = if mie { r.capo.to.first() } else { r.filo.last().and_then(|m| m.from.first()) };
            if chi.is_some_and(|c| c.address.eq_ignore_ascii_case(indirizzo)) && let Some(x) = self.modello.row_data(n) { self.modello.set_row_data(n, RigaElenco { foto: i.clone(), ..x }) }
        }
        let filo = self.f.get_filo();
        if let Some(r) = self.aperta.borrow().as_ref() { for (n, m) in r.filo.iter().enumerate() { if m.from.first().is_some_and(|c| c.address.eq_ignore_ascii_case(indirizzo)) && let Some(x) = filo.row_data(n) { filo.set_row_data(n, VoceFilo { foto: i.clone(), ..x }) } } }
    }

    // ---- actions ----
    pub fn riga(&self, n: i32) -> Option<Riga> { self.righe.borrow().get(n as usize).cloned() }
    fn scelte(&self) -> Vec<Riga> { let s = self.segnate.borrow(); self.righe.borrow().iter().filter(|r| s.contains(&r.capo.rif)).cloned().collect() }
    /// It shows at once; if the server says no, everything goes back.
    pub fn agisci(self: &Rc<Self>, rif: Vec<Rif>, azione: Value, detto: Option<String>) {
        if rif.is_empty() { return }
        let prima = self.p.borrow_mut().subito(&rif, &azione);
        let via = !matches!(azione["type"].as_str(), Some("seen" | "flagged"));
        if via { self.segnate.borrow_mut().retain(|r| !rif.contains(r)); if self.aperta.borrow().as_ref().is_some_and(|r| r.membri.iter().any(|m| rif.contains(&m.rif))) { self.dopo_aperta() } }
        else { self.segui_aperta() }
        self.disegna();
        let (api, corpo) = (self.api.clone(), stato::corpo_azione(&rif, &azione));
        let prima = SoloQui(prima);
        self.fai(async move { api.manda("POST", "api/messages/actions", corpo).await }, move |a, r| { let prima = prima; match r {
            Ok(v) => { if let Some(d) = detto { let u = v["undo"].as_array().cloned().unwrap_or_default(); a.avvisa(&d, (!u.is_empty()).then(|| (tr!("Annulla§disfa"), Box::new(move |a: &Rc<App>| a.annulla(u)) as Fai))) } a.cartelle() }
            Err(e) => { a.p.borrow_mut().torna(prima.0); a.segui_aperta(); a.disegna(); a.sbaglio(&e) }
        } });
    }
    /// Done, and it can be undone.
    pub fn fatto_con_ritorno(self: &Rc<Self>, t: &str, undo: Vec<Value>) { self.avvisa(t, (!undo.is_empty()).then(|| (tr!("Annulla§disfa"), Box::new(move |a: &Rc<App>| a.annulla(undo)) as Fai))) }
    fn annulla(self: &Rc<Self>, l: Vec<Value>) {
        let api = self.api.clone();
        self.fai(async move {
            for u in l { let rif: Vec<Rif> = u["uids"].as_array().into_iter().flatten().filter_map(|n| Some(Rif { account_id: u["accountId"].as_str()?.into(), folder: u["folder"].as_str()?.into(), uid: n.as_i64()?, uid_validity: u["uidValidity"].as_str()?.into() })).collect(); api.manda("POST", "api/messages/actions", stato::corpo_azione(&rif, &json!({"type": "move", "destination": u["restoreTo"]}))).await?; }
            Ok(())
        }, |a, r| { if let Err(e) = r { a.sbaglio(&e) } a.p.borrow_mut().giro += 1; a.leggi(false, false); a.cartelle() });
    }
    pub fn segna_lette(self: &Rc<Self>, l: &[Riga], si: bool) { self.agisci(stato::da_segnare(l, si), json!({"type": "seen", "value": si}), None) }
    fn stelle(self: &Rc<Self>, l: &[Riga], si: bool) { self.agisci(stato::da_stellare(l, si), json!({"type": "flagged", "value": si}), None) }
    fn archivia(self: &Rc<Self>, l: &[Riga]) { self.agisci(stato::tutti(l), json!({"type": "archive"}), Some(tr!("Archiviato"))) }
    fn elimina(self: &Rc<Self>, l: Vec<Riga>) {
        let per_sempre = { let p = self.p.borrow(); l.iter().any(|r| p.uso(&r.capo.rif.account_id, &r.capo.rif.folder) == "trash") };
        let via = move |a: &Rc<App>| a.agisci(stato::tutti(&l), json!({"type": "delete"}), Some(tr!("Eliminato")));
        if per_sempre { self.chiedi(&tr!("Eliminare per sempre?"), &tr!("Il messaggio non si potrà più recuperare."), &tr!("Elimina"), true, via) } else { via(self) }
    }
    fn sposta_in(self: &Rc<Self>, l: &[Riga], cartella: &str, nome: &str) { self.agisci(stato::tutti(l), json!({"type": "move", "destination": cartella}), Some(tr!("Spostato in {0}", nome))) }
    fn per_uso(self: &Rc<Self>, l: &[Riga], uso: &str) {
        for r in l { let f = self.p.borrow().caselle.iter().find(|c| c.id == r.capo.rif.account_id).and_then(|c| c.per_uso(uso)).map(|f| (f.path.clone(), f.nome())); match f { Some((c, n)) => self.sposta_in(std::slice::from_ref(r), &c, &n), None => self.di(&tr!("Questa casella non ha una cartella Spam.")) } }
    }
    fn menu_sposta(self: &Rc<Self>, l: Vec<Riga>, x: f32, y: f32) {
        let Some(primo) = l.first().map(|r| r.capo.rif.clone()) else { return };
        if l.iter().any(|r| r.capo.rif.account_id != primo.account_id) { return self.di(&tr!("Scegli messaggi della stessa casella")) }
        let voci: Vec<VoceSopra> = self.p.borrow().caselle.iter().find(|c| c.id == primo.account_id).map(|c| c.ordinate().iter().filter(|f| f.path != primo.folder && f.uso() != "snoozed").map(|f| voce(&f.path, icona_uso(f.uso()), f.nome())).collect()).unwrap_or_default();
        self.apri_menu(x, y, voci, move |a, id| { let n = a.p.borrow().caselle.iter().find(|c| c.id == primo.account_id).and_then(|c| c.cartelle.iter().find(|f| f.path == id)).map(|f| f.nome()).unwrap_or_default(); a.sposta_in(&l, id, &n) });
    }
    fn menu_posticipa(self: &Rc<Self>, l: Vec<Riga>, x: f32, y: f32) {
        let voci = tempo::rinvii(chrono::Local::now()).into_iter().map(|(n, t)| VoceSopra { nota: tempo::torna(t).into(), ..voce(&t.to_string(), "i_sveglia", n) }).collect();
        self.apri_menu(x, y, voci, move |a, id| if let Ok(t) = id.parse::<i64>() { a.agisci(stato::tutti(&l), json!({"type": "snooze", "until": tempo::iso(t)}), Some(tr!("Posticipato a {0}", tempo::torna(t)))) });
    }
    fn menu_riga(self: &Rc<Self>, r: Riga, x: f32, y: f32, letto: bool) {
        let uso = self.p.borrow().uso(&r.capo.rif.account_id, &r.capo.rif.folder).to_string();
        let mie = matches!(uso.as_str(), "sent" | "drafts");
        let mut v = vec![];
        if !letto { v.push(voce("rispondi", "i_rispondi", tr!("Rispondi"))); v.push(voce("inoltra", "i_inoltra", tr!("Inoltra"))) }
        v.push(if r.letta() { voce("nonletto", "i_non_letto", tr!("Segna da leggere")) } else { voce("letto", "i_letto", tr!("Segna letto")) });
        v.push(if r.stella() { VoceSopra { tinta: self.f.global::<C>().get_stella(), ..voce("nostella", "i_stella_piena", tr!("Togli il contrassegno")) } } else { voce("stella", "i_stella", tr!("Contrassegna")) });
        if uso != "archive" { v.push(voce("archivia", "i_archivia", tr!("Archivia"))) }
        v.push(if uso == "snoozed" { voce("riporta", "i_arrivo", tr!("Riporta ora")) } else { voce("posticipa", "i_sveglia", tr!("Posticipa")) });
        v.push(voce("sposta", "i_sposta", tr!("Sposta in…")));
        if !mie { v.push(voce("gruppo", "i_gruppo", tr!("Gruppo del mittente"))); if !self.p.borrow().argomenti.is_empty() { v.push(voce("categoria", "i_categorie", tr!("Categoria"))) } v.push(if uso == "junk" { voce("nospam", "i_scudo", tr!("Non è spam")) } else { voce("spam", "i_spam", tr!("È spam")) }) }
        if letto { v.push(voce("stampa", "i_stampa", tr!("Stampa"))) }
        v.push(VoceSopra { rosso: true, ..voce("elimina", "i_elimina", tr!("Elimina")) });
        self.apri_menu(x, y, v, move |a, id| a.comando(id, vec![r], x, y));
    }
    pub fn comando(self: &Rc<Self>, id: &str, l: Vec<Riga>, x: f32, y: f32) {
        match id {
            "letto" => self.segna_lette(&l, true), "nonletto" => self.segna_lette(&l, false),
            "stella" => self.stelle(&l, true), "nostella" => self.stelle(&l, false),
            "archivia" => self.archivia(&l), "elimina" => self.elimina(l), "spam" => self.per_uso(&l, "junk"), "nospam" => self.per_uso(&l, "inbox"),
            "riporta" => self.agisci(stato::tutti(&l), json!({"type": "unsnooze"}), Some(tr!("Riportato nella posta in arrivo"))),
            "posticipa" => self.menu_posticipa(l, x, y), "sposta" => self.menu_sposta(l, x, y),
            "stampa" => self.pagina.stampa(),
            "gruppo" => {
                let Some(chi) = l.first().and_then(|r| r.filo.last()).and_then(|m| m.from.first()).map(|p| p.address.clone()) else { return };
                let ora = l[0].capo.category.clone();
                let una = |id: &str, i: &str, n: String| VoceSopra { segno: ora == id, ..voce(id, i, n) };
                self.apri_menu(x, y, vec![una("person", "i_persone", tr!("Persone")), una("notification", "i_campana", tr!("Notifiche")), una("newsletter", "i_giornale", tr!("Newsletter")), una("", "i_gruppo", tr!("Decidi da solo"))], move |a, id| {
                    let k = if id.is_empty() { Value::Null } else { id.into() };
                    a.manda("POST", "api/categories".into(), json!({"address": chi, "category": k}), |a, _| { a.di(&tr!("Fatto: vale anche per i prossimi messaggi.")); a.leggi(false, false) });
                });
            }
            "categoria" => {
                let rif = stato::tutti(&l);
                let ora = l.first().and_then(|r| r.capo.topic.clone()).unwrap_or_default();
                let mut v: Vec<VoceSopra> = self.p.borrow().argomenti.iter().filter_map(|t| Some(VoceSopra { segno: t["id"] == ora.as_str(), ..voce(t["id"].as_str()?, "i_categorie", t["name"].as_str()?.into()) })).collect();
                v.push(VoceSopra { segno: ora.is_empty(), ..voce("", "i_chiudi", tr!("Nessuna")) });
                self.apri_menu(x, y, v, move |a, id| a.categoria(rif, id.into(), false));
            }
            "rispondi" | "tutti" | "inoltra" => crate::scrivi::rispondi(self, id, &l[0]),
            _ => {}
        }
    }
    /// The server learns from the correction; with `mittente` it holds for everything they send.
    fn categoria(self: &Rc<Self>, rif: Vec<Rif>, id: String, mittente: bool) {
        let v = json!({"messages": rif, "topic": if id.is_empty() { Value::Null } else { id.as_str().into() }, "sender": mittente});
        self.manda("POST", "api/topics/said".into(), v, move |a, _| {
            a.leggi(false, false); a.cartelle();
            if mittente { return a.di(&tr!("Fatto: vale anche per i prossimi messaggi.")) }
            a.avvisa(&tr!("Categoria cambiata"), Some((tr!("Sempre, da questo mittente"), Box::new(move |a: &Rc<App>| a.categoria(rif, id, true)))));
        });
    }
    fn menu_cartella(self: &Rc<Self>, v: VoceCartella, x: f32, y: f32) {
        if v.tipo != "posta" && v.tipo != "titolo" || v.id == stato::ARGOMENTO { return }
        let d = Dove::di((!v.id.is_empty()).then_some(&v.id), if v.tipo == "titolo" { "INBOX" } else { &v.cartella });
        self.apri_menu(x, y, vec![voce("letto", "i_tutti_letti", tr!("Segna tutto come letto"))], move |a, _| a.tutto_letto(d));
    }
    fn tutto_letto(self: &Rc<Self>, d: Dove) {
        self.manda("POST", "api/folders/read".into(), json!({"accountId": d.casella, "folder": d.cartella}), |a, v| {
            a.p.borrow_mut().giro += 1; a.leggi(false, false); a.cartelle();
            if v["pending"] == true { return a.di(&tr!("Segno tutto come letto: ti avviso quando ho finito")) }
            let rif: Vec<Rif> = v["marked"].as_array().into_iter().flatten().flat_map(|m| m["uids"].as_array().cloned().unwrap_or_default().into_iter().filter_map(|n| Some(Rif { account_id: m["accountId"].as_str()?.into(), folder: m["folder"].as_str()?.into(), uid: n.as_i64()?, uid_validity: m["uidValidity"].as_str()?.into() })).collect::<Vec<_>>()).collect();
            if rif.is_empty() { a.di(&tr!("Era già tutto letto")) } else { a.avvisa(&tr!("Segnati come letti: {0}", rif.len()), Some((tr!("Annulla§disfa"), Box::new(move |a| for l in rif.chunks(1000) { a.agisci(l.to_vec(), json!({"type": "seen", "value": false}), None) })))) }
        });
    }

    // ---- reading ----
    pub fn chiudi_lettura(&self) { *self.aperta.borrow_mut() = None; *self.letto.borrow_mut() = None; self.f.set_aperta(false) }
    /// The next one in its place, as when tidying up one after the other.
    fn dopo_aperta(self: &Rc<Self>) {
        let n = self.aperta.borrow().as_ref().and_then(|a| self.righe.borrow().iter().position(|r| r.capo.rif == a.capo.rif));
        self.chiudi_lettura();
        self.mossa.set(None);
        let p = self.p.borrow().righe();
        let Some(r) = n.and_then(|n| p.get(n).or(p.last()).cloned()) else { return };
        self.apri_riga(r, false);
    }
    fn segui_aperta(&self) {
        let mut a = self.aperta.borrow_mut();
        let Some(r) = a.as_mut() else { return };
        let p = self.p.borrow();
        for m in r.filo.iter_mut().chain(&mut r.membri).chain([&mut r.capo]) { if let Some(x) = p.messaggi.iter().chain(&p.altri).find(|x| x.rif == m.rif) { *m = x.clone() } }
        self.f.set_aperta_stella(r.stella());
    }
    pub fn apri_riga(self: &Rc<Self>, r: Riga, segna: bool) {
        if r.capo.draft { return crate::scrivi::bozza(self, &r.capo.rif) }
        let n = r.filo.iter().position(|m| !m.seen).unwrap_or(r.filo.len() - 1);
        self.f.set_oggetto(if r.capo.subject.trim().is_empty() { tr!("(senza oggetto)").into() } else { testo(&r.capo.subject) });
        self.f.set_aperta_stella(r.stella()); self.f.set_aperta(true);
        let mut foto = vec![];
        { let p = self.p.borrow(); let ora = chrono::Local::now();
          self.f.set_filo(modello(r.filo.iter().map(|m| { let c = m.from.first().cloned().unwrap_or_default(); let a = m.to.iter().map(|x| if p.mio(&x.address) { tr!("io") } else { x.vista().to_string() }).collect::<Vec<_>>().join(", ");
              VoceFilo { chiave: "".into(), chi: if p.mio(&c.address) { tr!("io").into() } else { testo(c.vista()) }, a: tr!("a {0}", if a.is_empty() { tr!("(nascosti)") } else { a }).into(), data: tempo::breve(tempo::istante(&m.date).unwrap_or(m.arrived), ora).into(), anteprima: testo(&m.snippet), iniziali: temi::iniziali(c.vista()).into(), tinta: temi::tinta_di(&c.address), foto: self.foto_di(&c, &mut foto).unwrap_or_default(), letta: m.seen } }).collect())); }
        for (e, v) in foto { self.chiedi_foto(e, v) }
        let gia = r.letta();
        *self.aperta.borrow_mut() = Some(r.clone());
        self.mostra(n as i32, None);
        if segna && !gia && self.p.borrow().preferenza("markReadOnOpen") != false { self.segna_lette(&[r], true) } else { self.disegna() }
    }
    fn chiave_letto(&self, r: &Rif) -> String { let p = self.p.borrow(); format!("m {} {} {} {}", stato::chiesto(r), lingua::adesso(), p.preferenza("alwaysShowImages"), p.preferenza("blockTrackers")) }
    /// `modo`: "&remote=1" with the pictures; None: as the settings say.
    fn mostra(self: &Rc<Self>, n: i32, modo: Option<&'static str>) {
        let Some(m) = self.aperta.borrow().as_ref().and_then(|r| r.filo.get(n as usize).cloned()) else { return };
        self.f.set_quale(n); self.f.set_leggo(true); self.f.set_errore_lettura("".into()); self.f.set_allegati(modello(vec![])); self.f.set_note(modello(vec![])); self.f.set_a_tutti(false); self.scudo(&Value::Null);
        *self.letto.borrow_mut() = None; self.bianco.set(false);
        let (api, s, rif, k) = (self.api.clone(), self.scorta.clone(), m.rif.clone(), (modo.is_none() && stato::tenibile(&m)).then(|| self.chiave_letto(&m.rif)));
        let r2 = rif.clone();
        self.fai(async move {
            if let Some(v) = k.as_ref().and_then(|k| s.leggi(k, 30 * scorta::GIORNO)).and_then(|b| serde_json::from_slice(&b).ok()) { return Ok(v) }
            let g = s.giro();
            let mut v = api.leggi(&format!("api/message?{}{}", stato::chiesto(&rif), modo.unwrap_or(""))).await?;
            incorpora(&api, &rif, &mut v).await;
            if let Some(k) = k { s.scrivi(&k, v.to_string().as_bytes(), g) }
            Ok(v)
        }, move |a, r| {
            // Meanwhile another one may have been opened.
            if a.corrente().is_none_or(|x| x != r2) { return }
            a.f.set_leggo(false);
            match r { Ok(v) => { *a.letto.borrow_mut() = Some(v); a.disegna_letto(); a.controlla(false) } Err(Errore::Server { scaduto: true, .. }) => a.f.set_errore_lettura(tr!("Il messaggio non è più qui.").into()), Err(e) => a.f.set_errore_lettura(e.spiega().into()) }
        });
    }
    pub fn corrente(&self) -> Option<Rif> { self.aperta.borrow().as_ref().and_then(|r| r.filo.get(self.f.get_quale() as usize)).map(|m| m.rif.clone()) }
    fn disegna_letto(&self) {
        self.disegna_testo();
        let l = self.letto.borrow();
        let Some(d) = l.as_ref() else { return };
        let p = self.p.borrow();
        let c = self.f.global::<C>();
        self.f.set_allegati(modello(d["attachments"].as_array().into_iter().flatten().enumerate().filter(|(_, a)| a["inline"] != true).map(|(n, a)| Allegato { indice: n as i32, nome: a["filename"].as_str().unwrap_or("").into(), peso: file::peso(a["size"].as_i64().unwrap_or(0)).into(), icona: file::icona(a["mimeType"].as_str().unwrap_or("")).into() }).collect()));
        let persone = |k: &str| serde_json::from_value::<Vec<Persona>>(d[k].clone()).unwrap_or_default();
        let mut altri: Vec<String> = [persone("from"), persone("to"), persone("cc")].concat().iter().filter(|x| !p.mio(&x.address)).map(|x| x.address.to_lowercase()).collect();
        altri.sort(); altri.dedup();
        self.f.set_a_tutti(altri.len() > 1);
        let mut note = vec![];
        let nota = |id: &str, i: &str, t: String, tinta: Color, azione: String, altra: String| Nota { id: id.into(), icona: i.into(), testo: t.into(), tinta, azione: azione.into(), altra: altra.into() };
        if let Some(t) = d["snoozedUntil"].as_str().and_then(tempo::istante) { note.push(nota("riporta", "i_sveglia", tr!("Posticipato: torna nella posta in arrivo {0}.", tempo::torna(t)), c.get_accento(), tr!("Riporta ora"), String::new())) }
        if let Some(s) = d["spam"].as_array().filter(|s| !s.is_empty()) { note.push(nota("spam", "i_scudo_attento", s.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" "), c.get_notifica(), tr!("È spam"), tr!("Non è spam"))) }
        if let Some(k) = d["code"].as_str() { note.push(nota("codice", "i_chiave", tr!("Codice: {0}", k), c.get_accento(), tr!("Copia"), String::new())) }
        if d["remoteContentBlocked"].as_i64().unwrap_or(0) > 0 {
            let dominio = if d["allowlistSkipped"].is_null() { d["senderDomain"]["display"].as_str() } else { None };
            note.push(nota("immagini", "i_senza_immagini", tr!("Immagini esterne bloccate"), c.get_tenue(), tr!("Mostra"), dominio.map(|x| tr!("Sempre da {0}", x)).unwrap_or_default()));
        }
        if let Some(t) = d["trackers"].as_object() { let chi = t["names"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", "); note.push(nota("pixel", "i_pixel", if t["blocked"] == true { tr!("Pixel di tracciamento bloccati: {0}", chi) } else { tr!("Pixel di tracciamento: {0}", chi) }, c.get_tenue(), String::new(), String::new())) }
        if d["unsubscribe"].is_object() { note.push(nota("disdici", "i_giornale", tr!("È una newsletter."), c.get_giornale(), tr!("Disiscriviti"), tr!("Non è una newsletter"))) }
        self.f.set_note(modello(note));
    }
    /// The text in the web view, with the theme's colours.
    fn disegna_testo(&self) {
        let l = self.letto.borrow();
        let Some(d) = l.as_ref() else { return };
        let t = self.tema();
        let (html, disegnato) = match d["html"].as_str() { Some(h) => (h.to_string(), d["htmlStyle"] == "designed"), None => (documento::da_testo(d["text"].as_str().unwrap_or("")), false) };
        let modo = if t.scuro && !self.bianco.get() { Modo::Scuro } else { Modo::Chiaro };
        self.pagina.mostra(documento::documento(&html, d["css"].as_str().unwrap_or(""), modo, disegnato, &t.foglio(), self.dati.leggi().scala as f32 / 100.0));
    }
    fn nota(self: &Rc<Self>, id: &str, altra: bool) {
        let (Some(rif), Some(r)) = (self.corrente(), self.aperta.borrow().clone()) else { return };
        let d = self.letto.borrow().clone().unwrap_or_default();
        let n = self.f.get_quale();
        let mittente = d["from"][0]["address"].as_str().unwrap_or("").to_string();
        match (id, altra) {
            ("riporta", _) => self.comando("riporta", vec![r], 0.0, 0.0),
            ("spam", false) => self.comando("spam", vec![r], 0.0, 0.0),
            ("spam", true) => self.manda("POST", "api/not-spam".into(), json!({"messages": [rif]}), move |a, _| { a.di(&tr!("Fatto: ne terrò conto.")); a.leggi(false, false); a.mostra(n, Some("")) }),
            ("codice", _) => { self.f.invoke_copia(d["code"].as_str().unwrap_or("").into()); self.di(&tr!("Copiato")) }
            ("immagini", false) => self.mostra(n, Some("&remote=1")),
            ("immagini", true) => self.manda("POST", "api/image-domains".into(), json!({"domain": d["senderDomain"]["domain"]}), move |a, _| { a.scorta.svuota(); a.mostra(n, None) }),
            ("disdici", true) => self.manda("POST", "api/categories".into(), json!({"address": mittente, "category": "notification"}), move |a, _| { a.di(&tr!("Fatto: vale anche per i prossimi messaggi.")); a.leggi(false, false); a.mostra(n, Some("")) }),
            ("disdici", false) => { let u = d["unsubscribe"].clone(); let s = |k: &str| u[k].as_str().unwrap_or("").to_string(); match u["kind"].as_str() {
                Some("clic") => self.chiedi(&tr!("Disiscriviti"), &tr!("Chiedere a {0} di non mandarti più questi messaggi? Chi li manda saprà che li hai aperti. Se è spam, meglio di no.", s("host")), &tr!("Disiscriviti"), false, move |a| a.manda("POST", "api/message/unsubscribe".into(), json!(rif), |a, _| a.di(&tr!("Richiesta accettata. Può servire qualche giorno perché smettano.")))),
                Some("mail") => crate::scrivi::a_chi(self, &s("mailto")),
                _ => file::fuori(&s("url")),
            } }
            _ => {}
        }
    }
    /// Viruses and signs of fraud: by itself it only colours the shield; touched, it says what it found.
    fn controlla(self: &Rc<Self>, chiesto: bool) {
        let Some(rif) = self.corrente() else { return };
        let mio = self.letto.borrow().as_ref().is_some_and(|d| d["from"].as_array().into_iter().flatten().any(|x| self.p.borrow().mio(x["address"].as_str().unwrap_or(""))));
        if mio && !chiesto { return }
        if let Some(v) = self.controllo.borrow().get(&rif).cloned() { self.scudo(&v); if chiesto { self.esito(&v) } return }
        let (api, corpo) = (self.api.clone(), { let mut v = json!(rif); v["once"] = true.into(); v });
        self.fai(async move { api.manda("POST", "api/message/check", corpo).await }, move |a, r| match r {
            Ok(v) => { a.controllo.borrow_mut().insert(rif.clone(), v.clone()); if a.corrente() == Some(rif) { a.scudo(&v); if chiesto || v["verdict"] == "danger" { a.esito(&v) } } }
            Err(e) => if chiesto { a.di(&tr!("Controllo non riuscito: {0}", e.spiega())) },
        });
    }
    fn scudo(&self, v: &Value) { let c = self.f.global::<C>(); let (i, t) = match v["verdict"].as_str() { Some("ok") => ("i_scudo", c.get_successo()), Some("danger") => ("i_scudo_no", c.get_pericolo()), Some(_) => ("i_scudo_attento", c.get_notifica()), None => ("i_scudo_vuoto", c.get_testo2()) }; self.f.set_scudo(i.into()); self.f.set_scudo_tinta(t) }
    fn esito(&self, v: &Value) {
        let c = self.f.global::<C>();
        let (t, tinta) = match v["verdict"].as_str() { Some("ok") => (tr!("Non ho trovato niente di sospetto"), c.get_successo()), Some("danger") => (tr!("Questo messaggio è pericoloso"), c.get_pericolo()), _ => (tr!("Fai attenzione"), c.get_notifica()) };
        let mut righe = vec![t]; righe.extend(v["notes"].as_array().into_iter().flatten().filter_map(|n| n["text"].as_str()).map(|x| format!("• {x}")));
        let mut l: Vec<Nota> = self.f.get_note().iter().filter(|n| n.id != "esito").collect();
        l.insert(0, Nota { id: "esito".into(), icona: self.f.get_scudo(), testo: righe.join("\n").into(), tinta, azione: "".into(), altra: "".into() });
        self.f.set_note(modello(l));
    }
    fn allegato(self: &Rc<Self>, n: i32, salva: bool) {
        let Some(rif) = self.corrente() else { return };
        let Some(x) = self.letto.borrow().as_ref().and_then(|d| d["attachments"].get(n as usize).cloned()) else { return };
        let nome = file::nome_sicuro(x["filename"].as_str().unwrap_or(""));
        let quale = match x["part"].as_str() { Some(p) => format!("part={}", q(p)), None => format!("index={}", x["index"].as_i64().unwrap_or(n as i64)) };
        let api = self.api.clone();
        self.di(&tr!("Scarico {0}…", nome));
        // What can run isn't opened from here.
        let salva = salva || file::eseguibile(&nome);
        self.fai(async move { let b = api.byte(&format!("api/attachment?{}&{quale}", stato::chiesto(&rif))).await?; file::salva(&nome, &b, !salva).map_err(|e| Errore::Server { testo: e.to_string(), stato: 0, scaduto: false, codice: false }) }, move |a, r| match r {
            Ok(f) if salva => { let d = f.parent().map(|p| p.to_path_buf()).unwrap_or_default(); a.avvisa(&tr!("Salvato: {0}", f.file_name().unwrap_or_default().to_string_lossy()), Some((tr!("Apri la cartella"), Box::new(move |_| file::apri(&d))))) }
            Ok(f) => { a.f.set_avviso_aperto(false); file::apri(&f) }
            Err(e) => a.sbaglio(&e),
        });
    }

    // ---- search ----
    fn cercando(self: &Rc<Self>, t: &str) {
        self.disegna_filtri(t);
        let (scritto, _) = filtri::scrivendo(t);
        let quante = if scritto.is_empty() { 50 } else { 5 };
        let recenti: Vec<Suggerimento> = filtri::recenti(&self.p.borrow().ricerche, t, quante).iter().map(|x| Suggerimento { tipo: "recente".into(), testo: x.into(), ..Default::default() }).collect();
        // The contacts found before stay until the new ones arrive: nothing flickers.
        let prima: Vec<Suggerimento> = if scritto.is_empty() { vec![] } else { self.f.get_suggerimenti().iter().filter(|s| s.tipo == "contatto").collect() };
        self.f.set_suggerimenti(modello(recenti.iter().cloned().chain(prima).collect()));
        let giro = self.ricerca.get() + 1; self.ricerca.set(giro);
        if scritto.is_empty() { return self.timer_cerca.stop() }
        self.timer_cerca.start(TimerMode::SingleShot, Duration::from_millis(140), move || con(|a| {
            let (api, s) = (a.api.clone(), scritto.clone());
            a.fai(async move { api.leggi(&format!("api/recipients?q={}", q(&s))).await }, move |a, r| {
                let Ok(v) = r else { return };
                if a.ricerca.get() != giro || !a.f.get_ricerca_aperta() { return }
                let l: Vec<Persona> = serde_json::from_value(v).unwrap_or_default();
                let mut foto = vec![];
                let mut tutti: Vec<Suggerimento> = a.f.get_suggerimenti().iter().filter(|s| s.tipo == "recente").collect();
                tutti.extend(l.iter().take(6).map(|p| Suggerimento { tipo: "contatto".into(), testo: testo(p.vista()), nota: if p.name.is_empty() { "".into() } else { testo(&p.address) }, iniziali: temi::iniziali(p.vista()).into(), tinta: temi::tinta_di(&p.address), foto: a.foto_di(p, &mut foto).unwrap_or_default() }));
                a.f.set_suggerimenti(modello(tutti));
                for (e, v) in foto { a.chiedi_foto(e, v) }
            });
        }));
    }
    fn disegna_filtri(&self, t: &str) {
        let v = |f: Filtro, id: &str, i: &str, n: String| { let x = f.valore(t); VoceSopra { segno: x.is_some(), nota: if matches!(f, Filtro::Allegati | Filtro::NonLetti | Filtro::Stella) { "".into() } else { x.unwrap_or_default().into() }, ..voce(id, i, n) } };
        self.f.set_filtri(modello(vec![v(Filtro::Da, "0", "i_utente", tr!("Da")), v(Filtro::A, "1", "i_invia", tr!("A")), v(Filtro::Oggetto, "2", "i_testo", tr!("Oggetto")), v(Filtro::Allegati, "3", "i_allegato", tr!("Allegati")), v(Filtro::NonLetti, "4", "i_non_letto", tr!("Da leggere")), v(Filtro::Stella, "5", "i_stella", tr!("Contrassegnate")), v(Filtro::Dopo, "6", "i_calendario", tr!("Dopo il")), v(Filtro::Prima, "7", "i_calendario", tr!("Prima del"))]));
    }
    fn filtro(self: &Rc<Self>, id: &str) {
        let Some(f) = id.parse::<usize>().ok().and_then(|n| filtri::TUTTI.get(n)) else { return };
        let t = self.f.get_cerca();
        let nuovo = if f.valore(&t).is_some() { f.senza(&t) } else { f.con(&t, lingua::adesso(), "") };
        let pronto = f.valore(&nuovo).is_some() || f.valore(&t).is_some();
        self.f.set_cerca(nuovo.as_str().into());
        self.cercando(&nuovo);
        if pronto && !self.f.get_ricerca_aperta() { self.cerca(&nuovo, false) }
    }
    fn suggerito(self: &Rc<Self>, s: Suggerimento) {
        if s.tipo == "recente" { return self.cerca(&s.testo, true) }
        let indirizzo = if s.nota.is_empty() { &s.testo } else { &s.nota };
        let t = filtri::con_persona(&self.f.get_cerca(), indirizzo);
        self.cerca(&t, true);
    }
    fn cerca(self: &Rc<Self>, t: &str, ricorda: bool) {
        let t = t.trim();
        self.f.set_ricerca_aperta(false); self.f.set_cerca(t.into()); self.disegna_filtri(t); self.f.invoke_fuoco_elenco();
        let d = Dove { cerca: t.into(), ..self.p.borrow().dove.clone() };
        if ricorda { self.ricorda(t) }
        if d != self.p.borrow().dove { self.vai(d) }
    }
    fn ricorda(self: &Rc<Self>, t: &str) {
        if t.is_empty() { return }
        { let mut p = self.p.borrow_mut(); p.ricerche.retain(|x| !x.eq_ignore_ascii_case(t)); p.ricerche.insert(0, t.into()); p.ricerche.truncate(50) }
        let (api, v) = (self.api.clone(), json!({"q": t}));
        self.fai(async move { api.manda("POST", "api/searches", v).await }, |a, r| if let Ok(v) = r { a.metti_ricerche(&v) });
    }
    fn metti_ricerche(&self, v: &Value) { if let Ok(l) = serde_json::from_value(v.clone()) { self.p.borrow_mut().ricerche = l } }

    // ---- wiring ----
    fn tasto(self: &Rc<Self>, t: &str, ctrl: bool, maiusc: bool) -> bool {
        use slint::platform::Key;
        let e = |k: Key| t == SharedString::from(k).as_str();
        if self.f.get_foglio_aperto() { if e(Key::Escape) { crate::foglio::indietro(self); return true } return false }
        if self.f.get_scrivo() { if e(Key::Escape) { crate::scrivi::chiudi(self); return true } return false }
        let righe = self.righe.borrow().len() as i32;
        let qui = self.aperta.borrow().as_ref().and_then(|a| self.righe.borrow().iter().position(|r| r.ha(&a.capo.rif))).map(|n| n as i32);
        let muovi = |d: i32| if righe > 0 { let n = qui.map_or(0, |q| (q + d).clamp(0, righe - 1)); if Some(n) != qui && let Some(r) = self.riga(n) { self.apri_riga(r, true); self.f.invoke_porta_a(n) } };
        let aperta = self.aperta.borrow().clone();
        let su = |id: &str| if let Some(r) = aperta.clone() { self.comando(id, vec![r], self.f.get_mail_x() + 180.0, 60.0) };
        if e(Key::DownArrow) || t == "j" { muovi(1) } else if e(Key::UpArrow) || t == "k" { muovi(-1) }
        else if e(Key::Escape) { if self.f.get_menu_aperto() { self.f.set_menu_aperto(false) } else if !self.segnate.borrow().is_empty() { self.segnate.borrow_mut().clear(); self.disegna() } else if !self.f.get_cerca().is_empty() { self.chiudi_ricerca() } else { self.chiudi_lettura(); self.disegna() } }
        else if e(Key::Delete) || t == "#" { if self.segnate.borrow().is_empty() { su("elimina") } else { self.elimina(self.scelte()) } }
        else if e(Key::F5) || ctrl && t == "r" { self.leggi(false, true); self.cartelle() }
        else if ctrl && (t == "f" || t == "k") || t == "/" { self.f.invoke_fuoco_ricerca(); self.cercando(&self.f.get_cerca()) }
        else if ctrl && t == "n" || t == "c" && !ctrl { crate::scrivi::nuovo(self) }
        else if ctrl && t == "p" { self.pagina.stampa() }
        else if ctrl && t == "a" { let l = self.righe.borrow().iter().map(|r| r.capo.rif.clone()).collect(); *self.segnate.borrow_mut() = l; self.disegna() }
        else if ctrl { return false }
        else if t == "r" { su("rispondi") } else if t == "a" || maiusc && t == "R" { su("tutti") } else if t == "f" { su("inoltra") }
        else if t == "e" { su("archivia") } else if t == "u" { su("nonletto") } else if t == "s" { if let Some(r) = &aperta { self.comando(if r.stella() { "nostella" } else { "stella" }, vec![r.clone()], 0.0, 0.0) } }
        else if t == "x" { if let Some(n) = qui { self.segna(n) } } else { return false }
        true
    }
    fn segna(self: &Rc<Self>, n: i32) { if let Some(r) = self.riga(n) { let mut s = self.segnate.borrow_mut(); if !s.remove(&r.capo.rif) { s.insert(r.capo.rif); } drop(s); self.disegna() } }
    fn chiudi_ricerca(self: &Rc<Self>) { self.f.set_ricerca_aperta(false); self.f.set_cerca("".into()); self.f.invoke_fuoco_elenco(); if !self.p.borrow().dove.cerca.is_empty() { let d = Dove { cerca: String::new(), ..self.p.borrow().dove.clone() }; self.vai(d) } }
    fn collega(self: &Rc<Self>) {
        // A cycle would keep everything alive forever: callbacks look the app up instead of holding it.
        let f = &self.f;
        f.on_pc_cambiato(|| con(|a| a.colori()));
        f.on_collega(|t| con(|a| a.prova_server(&t, None)));
        f.on_conferma_certificato(|| con(|a| { let c = a.certificato.borrow_mut().take(); if let Some((k, u)) = c { a.f.set_impronta("".into()); a.prova_server(&u, Some(k)) } }));
        f.on_cambia_server(|| con(|a| { a.certificato.borrow_mut().take(); a.f.set_impronta("".into()); a.f.set_errore("".into()); a.f.set_indirizzo("".into()); a.f.set_schermata("collega".into()) }));
        f.on_entra(|u, p, k| con(|a| a.entra(&u, &p, &k)));
        f.on_sblocca(|| con(|a| crate::blocco::sblocca(a)));
        f.on_larghezze(|| con(|a| { let (m, e) = (a.f.get_menu_largo(), a.f.get_elenco_largo()); a.dati.cambia(|i| { i.menu_largo = m; i.elenco_largo = e }) }));
        f.on_vai(|v| con(|a| { if crate::scrivi::aperto() { crate::scrivi::chiudi(a) } a.voce_menu(v) }));
        f.on_destro_cartella(|v, x, y| con(|a| a.menu_cartella(v, x, y)));
        f.on_piede(|q| con(|a| a.piede(&q)));
        f.on_apri(|n, piu| con(|a| if piu || !a.segnate.borrow().is_empty() { a.segna(n) } else if let Some(r) = a.riga(n) { if !a.p.borrow().dove.cerca.is_empty() { let t = a.p.borrow().dove.cerca.clone(); a.ricorda(&t) } a.apri_riga(r, true) }));
        f.on_segna(|n| con(|a| a.segna(n)));
        f.on_stella(|n| con(|a| if let Some(r) = a.riga(n) { let si = !r.stella(); a.stelle(&[r], si) }));
        f.on_archivia(|n| con(|a| if let Some(r) = a.riga(n) { a.archivia(&[r]) }));
        f.on_elimina(|n| con(|a| if let Some(r) = a.riga(n) { a.elimina(vec![r]) }));
        f.on_destro_riga(|n, x, y| con(|a| if let Some(r) = a.riga(n) { a.menu_riga(r, x, y, false) }));
        f.on_ancora(|| con(|a| a.ancora()));
        f.on_rileggi(|| con(|a| { a.leggi(false, true); a.cartelle() }));
        f.on_solo_non_letti(|| con(|a| { let d = a.p.borrow().dove.clone(); a.vai(Dove { non_letti: !d.non_letti, ..d }) }));
        f.on_tutto_letto(|| con(|a| { let d = a.p.borrow().dove.clone(); a.chiedi(&tr!("Segna tutto come letto"), &a.f.get_titolo(), &tr!("Segna letto"), false, move |a| a.tutto_letto(d)) }));
        f.on_scrivi(|| con(crate::scrivi::nuovo));
        f.on_gruppo(|q| con(|a| if q == "niente" { a.segnate.borrow_mut().clear(); a.disegna() } else { let l = a.scelte(); a.comando(&q, l, a.f.get_menu_largo() + 180.0, 108.0) }));
        f.on_cercando(|t| con(|a| a.cercando(&t)));
        f.on_cerca_ora(|t| con(|a| a.cerca(&t, true)));
        f.on_suggerito(|s| con(|a| a.suggerito(s)));
        f.on_togli_recente(|t| con(|a| { a.p.borrow_mut().ricerche.retain(|x| *x != t.as_str()); a.cercando(&a.f.get_cerca()); a.manda("POST", "api/searches/remove".into(), json!({"q": t.as_str()}), |a, v| a.metti_ricerche(&v)) }));
        f.on_filtro(|id| con(|a| a.filtro(&id)));
        f.on_chiudi_ricerca(|| con(|a| a.chiudi_ricerca()));
        f.on_mostra(|n| con(|a| a.mostra(n, None)));
        f.on_comando(|id, x, y| con(|a| { let Some(r) = a.aperta.borrow().clone() else { return }; match id.as_str() { "altro" => a.menu_riga(r, x, y, true), "controlla" => a.controlla(true), "sfondo" => { a.bianco.set(!a.bianco.get()); a.disegna_testo() } "stella" if r.stella() => a.comando("nostella", vec![r], x, y), id => a.comando(id, vec![r], x, y) } }));
        f.on_allegato(|n, q| con(|a| a.allegato(n, q == "salva")));
        f.on_nota(|id, altra| con(|a| a.nota(&id, altra)));
        f.on_scelta(|id| con(|a| { let s = a.menu.borrow_mut().take(); if let Some(s) = s { s(a, &id) } }));
        f.on_risposta(|si| con(|a| { let d = a.domanda.borrow_mut().take(); if si && let Some(d) = d { d(a) } }));
        f.on_avviso_tocco(|| con(|a| { a.f.set_avviso_aperto(false); let v = a.avviso.borrow_mut().take(); if let Some(v) = v { v(a) } }));
        f.on_foglio_fai(|id, q, x, y| con(|a| crate::foglio::tocco(a, &id, &q, (x, y))));
        f.on_foglio_scritto(|k, t| crate::foglio::scrivi(&k, t.as_str()));
        f.on_foglio_chiudi(|| con(crate::foglio::indietro));
        f.on_s_fai(|q, x, y| con(|a| crate::scrivi::tocco(a, &q, x, y)));
        f.on_s_scritto(|q, t| con(|a| crate::scrivi::scritto(a, &q, &t)));
        f.on_s_contatto(|t| con(|a| crate::scrivi::contatto(a, &t)));
        f.on_s_togli(|n| con(|a| crate::scrivi::togli(a, n as usize)));
        f.on_tasto(|t, c, m| { let mut r = false; con(|a| r = a.tasto(&t, c, m)); r });
    }
    fn voce_menu(self: &Rc<Self>, v: VoceCartella) {
        match v.tipo.as_str() {
            "titolo" => { let id = v.id.to_string(); let si = !v.aperta; self.chiuse.borrow_mut().insert(id, si); self.disegna_cartelle() }
            "posta" => { crate::altro::chiudi(self); self.f.set_cerca("".into()); self.f.set_ricerca_aperta(false); self.chiudi_lettura(); self.vai(Dove::di((!v.id.is_empty()).then_some(&v.id), &v.cartella)) }
            t => crate::altro::apri(self, t),
        }
    }
    fn piede(self: &Rc<Self>, q: &str) {
        match q {
            "tema" => { let ora = self.dati.leggi().tema; let voci = std::iter::once("system").chain(temi::TEMI.iter().map(|t| t.id)).map(|id| VoceSopra { segno: ora == id, ..voce(id, if id == "system" { "i_computer" } else if temi::tema(id, false).scuro { "i_luna" } else { "i_sole" }, temi::nome(id)) }).collect(); self.apri_menu(self.f.get_menu_largo() - 40.0, 54.0, voci, |a, id| a.preferenza("theme", id.into())) }
            "esci" => self.chiedi(&tr!("Esci"), &tr!("Uscire da Posta su questo computer?"), &tr!("Esci"), true, |a| { let api = a.api.clone(); a.rt.spawn(async move { let _ = api.apri("POST", "auth/logout", Corpo::Niente, 10).await; poi(|a| { a.dati.entra(None); a.uscito() }) }); }),
            q => crate::altro::apri(self, q),
        }
    }
    /// The server wants them all together, and gives them back as they are now.
    pub fn preferenza(self: &Rc<Self>, k: &str, v: Value) { self.preferenza_poi(k, v, |_| {}) }
    pub fn preferenza_poi(self: &Rc<Self>, k: &str, v: Value, poi: impl FnOnce(&Rc<App>) + Send + 'static) {
        let mut tutte = self.p.borrow().io["preferences"].clone();
        if !tutte.is_object() { return }
        tutte[k] = v;
        let dopo = tutte.clone();
        self.manda("PUT", "api/preferences".into(), tutte, move |a, r| { a.p.borrow_mut().io["preferences"] = if r["theme"].is_string() { r } else { dopo }; a.segui(); poi(a) });
    }
    fn prova_server(self: &Rc<Self>, t: &str, chiave: Option<String>) {
        let u = match rete::indirizzo(t) { Ok(u) => u, Err(e) => return self.f.set_errore(e.into()) };
        self.f.set_errore("".into()); self.f.set_attesa(true);
        self.rt.spawn(async move { let r = rete::prova(&u, chiave.as_deref()).await; poi(move |a| {
            a.f.set_attesa(false);
            match r {
                Ok(None) => { a.dati.cambia(|i| { i.indirizzo = u.to_string(); i.chiave = chiave; i.ultimo = 0 }); a.f.set_indirizzo("".into()); a.f.set_schermata("accesso".into()) }
                Ok(Some(c)) => { *a.certificato.borrow_mut() = Some((c.chiave, u.to_string())); a.f.set_impronta(c.impronta.into()) }
                Err(e) => a.f.set_errore(e.into()),
            }
        }) });
    }
    fn entra(self: &Rc<Self>, u: &str, p: &str, k: &str) {
        self.f.set_errore("".into()); self.f.set_attesa(true);
        let (api, v) = (self.api.clone(), json!({"username": u.trim(), "password": p, "code": k.trim()}));
        self.rt.spawn(async move { let r = api.manda("POST", "auth/password/login", v).await; poi(move |a| {
            a.f.set_attesa(false);
            match r {
                Ok(_) if a.dati.accesso().is_some() => { a.f.set_codice(false); a.comincia(); crate::avvisi::sveglia() }
                Ok(_) => a.f.set_errore(Errore::Uscito.spiega().into()),
                Err(Errore::Server { codice: true, testo, .. }) => { if a.f.get_codice() { a.f.set_errore(testo.into()) } a.f.set_codice(true) }
                Err(e) => a.f.set_errore(e.spiega().into()),
            }
        }) });
    }
    // ---- the window ----
    /// The title bar follows the theme too.
    fn barra(&self) {
        #[cfg(windows)]
        {
            use windows::Win32::{Foundation::HWND, Graphics::Dwm::{DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute}};
            let h = crate::blocco::finestra(self);
            if h == 0 { return }
            let t = self.tema(); let (scuro, f) = (t.scuro as i32, t.tinte[0]);
            // Windows wants the colour the other way round; before Windows 11 it ignores it.
            let bgr = (f & 0xff) << 16 | f & 0xff00 | f >> 16;
            unsafe { let _ = DwmSetWindowAttribute(HWND(h as *mut _), DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const scuro).cast(), 4); let _ = DwmSetWindowAttribute(HWND(h as *mut _), DWMWA_CAPTION_COLOR, (&raw const bgr).cast(), 4); }
        }
    }
    /// The first time it's shown: all of it on the screen, whole if the screen is small.
    fn dentro_schermo(&self) {
        use slint::winit_030::{WinitWindowAccessor, winit::dpi::PhysicalPosition};
        self.f.window().with_winit_window(|w| {
            let (Some(m), Ok(p)) = (w.current_monitor(), w.outer_position()) else { return };
            match posto_giusto((p.x, p.y), w.outer_size().into(), m.position().into(), m.size().into()) { None => w.set_maximized(true), Some((x, y)) if (x, y) != (p.x, p.y) => w.set_outer_position(PhysicalPosition::new(x, y)), _ => {} }
        });
    }
    pub fn davanti(self: &Rc<Self>) {
        thread_local!(static VISTA: Cell<bool> = const { Cell::new(false) });
        let prima = !VISTA.replace(true);
        let _ = self.f.show();
        self.barra();
        if prima { slint::Timer::single_shot(Duration::from_millis(60), || con(|a| { a.barra(); a.dentro_schermo() })) }
        self.f.window().set_minimized(false);
        #[cfg(windows)]
        { let h = crate::blocco::finestra(self); if h != 0 { unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(windows::Win32::Foundation::HWND(h as *mut _)); } } }
        if crate::blocco::chiuso(self) { self.blocca(); crate::blocco::sblocca(self) }
    }
    pub fn nascondi(&self) {
        let w = self.f.window();
        if !w.is_maximized() && !w.is_minimized() { let s = w.size().to_logical(w.scale_factor()); self.dati.cambia(|i| i.finestra = (s.width as u32, s.height as u32)) }
        let _ = self.f.hide();
    }
    /// The mail goes off the screen, and out of the web view too.
    pub fn blocca(&self) { self.f.set_errore("".into()); self.f.set_schermata("blocco".into()) }
    pub fn scrive(&self) -> bool { crate::scrivi::aperto() }
    pub fn occupata(&self) -> bool { self.scrive() || self.f.window().is_visible() && !self.f.window().is_minimized() }
    /// Something may have changed on the server.
    pub fn rinfresca(self: &Rc<Self>) { if self.f.get_schermata() == "posta" && self.dati.accesso().is_some() { self.leggi(false, false); self.cartelle() } }
    /// A notification was touched: "/?open=account.validity.uid", in some folder.
    pub fn apri_avviso(self: &Rc<Self>, u: &str) {
        self.davanti();
        if self.f.get_schermata() != "posta" { return }
        let Some(x) = stato::da_avviso(u) else { return };
        if x.impostazioni { return crate::altro::apri(self, "impostazioni") }
        let Some((casella, validita, uid)) = x.quale else { return };
        self.vai(Dove::di(x.una.then_some(casella.as_str()), &x.cartella));
        let rif = Rif { account_id: casella, folder: x.cartella, uid, uid_validity: validita };
        let api = self.api.clone();
        let r2 = rif.clone();
        self.fai(async move { api.leggi(&format!("api/message?{}", stato::chiesto(&r2))).await }, move |a, r| match r {
            Ok(v) => { let m = stato::da_letto(&rif, &v); let r = Riga::sola(m); a.apri_riga(r, true) }
            Err(e) => a.sbaglio(&e),
        });
    }
    /// At every turn of the window: the web view follows its place.
    pub fn giro(self: &Rc<Self>) { let f = &self.f; let k = f.window().scale_factor(); self.pagina.segui(f, (f.get_mail_x() * k, f.get_mail_y() * k, f.get_mail_w() * k, f.get_mail_h() * k), f.get_mail_visibile(), file::fuori_da_pagina); crate::scrivi::segui(self) }
}
/// Goes to the network's thread and back without being touched there.
struct SoloQui<T>(T);
unsafe impl<T> Send for SoloQui<T> {}

/// Where a window goes so that it stays on its screen; None: it doesn't fit. The bar at the bottom takes some room.
fn posto_giusto(p: (i32, i32), g: (u32, u32), schermo: (i32, i32), misura: (u32, u32)) -> Option<(i32, i32)> {
    let (l, a) = (misura.0 as i32 - g.0 as i32, misura.1 as i32 - 60 - g.1 as i32);
    (l >= 0 && a >= 0).then(|| (p.0.clamp(schermo.0, schermo.0 + l), p.1.clamp(schermo.1, schermo.1 + a)))
}
pub fn voce(id: &str, icona: &str, nome: String) -> VoceSopra { VoceSopra { id: id.into(), icona: icona.into(), nome: nome.into(), nota: "".into(), rosso: false, segno: false, tinta: NIENTE } }
fn icona_uso(u: &str) -> &'static str { match u { "inbox" => "i_arrivo", "sent" => "i_invia", "drafts" => "i_bozze", "archive" => "i_archivia", "all" => "i_tutte", "junk" => "i_spam", "trash" => "i_elimina", "flagged" => "i_stella", "snoozed" => "i_sveglia", _ => "i_cartella" } }
async fn pagina(api: &Api, via: &str) -> Esito<stato::Pagina> { let v = api.leggi(via).await?; serde_json::from_value(v).map_err(|e| Errore::Server { testo: e.to_string(), stato: 0, scaduto: false, codice: false }) }
/// In large messages the pictures inside the text come apart: they are put back in their place.
pub async fn incorpora(api: &Api, rif: &Rif, v: &mut Value) {
    use base64::{Engine, engine::general_purpose::STANDARD};
    if v["partial"] != true { return }
    let Some(mut html) = v["html"].as_str().map(String::from) else { return };
    for a in v["attachments"].as_array().cloned().unwrap_or_default() {
        let (Some(p), Some(t)) = (a["part"].as_str(), a["mimeType"].as_str().filter(|t| t.starts_with("image/") && !t.contains('"'))) else { continue };
        let segno = format!("data-posta-part=\"{p}\"");
        if !html.contains(&segno) || a["size"].as_i64().unwrap_or(0) > 20 << 20 { continue }
        if let Ok(b) = api.byte(&format!("api/attachment?{}&part={}", stato::chiesto(rif), q(p))).await { html = html.replace(&segno, &format!("src=\"data:{t};base64,{}\"", STANDARD.encode(b))) }
    }
    v["html"] = html.into();
}
/// Only the rows that changed are touched, so the list stays where it is.
fn aggiorna<T: Clone + PartialEq + 'static>(m: &VecModel<T>, l: Vec<T>) {
    let prima = m.row_count();
    for (n, x) in l.iter().take(prima).enumerate() { if m.row_data(n).as_ref() != Some(x) { m.set_row_data(n, x.clone()) } }
    if l.len() > prima { m.extend(l.into_iter().skip(prima)) } else { while m.row_count() > l.len() { m.remove(m.row_count() - 1); } }
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn finestra_sullo_schermo() {
        let s = (1920, 1080);
        assert_eq!(posto_giusto((900, 500), (1280, 820), (0, 0), s), Some((640, 200)));
        assert_eq!(posto_giusto((100, 50), (1280, 820), (0, 0), s), Some((100, 50)));
        assert_eq!(posto_giusto((0, 0), (1280, 820), (-1920, 0), s), Some((-1280, 0)));
        assert_eq!(posto_giusto((0, 0), (1280, 820), (0, 0), (1024, 768)), None);
    }
}

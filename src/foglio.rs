//! A page of cards over the mail: settings, mailboxes, calendar and the rest are described here piece by piece and drawn by
//! `ui/foglio.slint`. What is typed stays here by name, so a page can be drawn again without losing it.
use crate::{Azione, Pezzo, Scheda, VoceSopra, api::Esito, app::{App, voce}};
use serde_json::Value;
use slint::{Color, ModelRc, VecModel};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

pub type Punto = (f32, f32);
type Fa = Rc<dyn Fn(&Rc<App>, &str, Punto)>;
#[derive(Default)]
struct Stato { nome: String, fai: HashMap<String, Fa>, chiudi: Option<Rc<dyn Fn(&Rc<App>)>>, scritto: HashMap<String, String>, dati: HashMap<String, Value>, giro: i32 }
thread_local!(static S: RefCell<Stato> = RefCell::default());

/// What is typed or chosen on this page.
pub fn v(k: &str) -> String { S.with_borrow(|s| s.scritto.get(k).cloned().unwrap_or_default()) }
pub fn c_e(k: &str) -> bool { S.with_borrow(|s| s.scritto.contains_key(k)) }
pub fn scrivi(k: &str, t: impl Into<String>) { let t = t.into(); S.with_borrow_mut(|s| { s.scritto.insert(k.into(), t); }) }
pub fn togli(k: &str) { S.with_borrow_mut(|s| { s.scritto.remove(k); s.dati.remove(k); }) }
/// What the server said for this page.
pub fn dato(k: &str) -> Option<Value> { S.with_borrow(|s| s.dati.get(k).cloned()) }
pub fn metti(k: &str, x: Value) { S.with_borrow_mut(|s| { s.dati.insert(k.into(), x); }) }
pub fn qui(nome: &str) -> bool { S.with_borrow(|s| s.nome == nome) }
fn questa() -> (String, i32) { S.with_borrow(|s| (s.nome.clone(), s.giro)) }
pub fn lista(v: &Value) -> Vec<Value> { v.as_array().cloned().unwrap_or_default() }
pub fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
pub fn n(v: &Value, k: &str) -> i64 { v[k].as_i64().unwrap_or(0) }

/// Asks the server and draws again, if the page is still there. What went wrong stays under "errore <k>".
pub fn chiedi(a: &Rc<App>, via: &str, k: &'static str, ridisegna: fn(&Rc<App>)) {
    let (api, via, dove) = (a.api.clone(), via.to_string(), questa());
    a.fai(async move { api.leggi(&via).await }, move |a, r| { if questa() != dove { return } arrivato(k, r); ridisegna(a) });
}
fn arrivato(k: &str, r: Esito<Value>) { match r { Ok(v) => { togli(&format!("errore {k}")); metti(k, v) } Err(e) => scrivi(&format!("errore {k}"), e.spiega()) } }
/// Sends something; the answer goes to `dopo` if the page is still there. Meanwhile nothing else can be sent.
pub fn manda(a: &Rc<App>, metodo: &'static str, via: String, corpo: Value, ridisegna: fn(&Rc<App>), dopo: impl FnOnce(&Rc<App>, Value) + Send + 'static) {
    if occupata() { return }
    scrivi("occupata", "1"); togli("errore"); ridisegna(a);
    let (api, dove) = (a.api.clone(), questa());
    a.fai(async move { api.manda(metodo, &via, corpo).await }, move |a, r| {
        if questa() != dove { if let Err(e) = r { a.sbaglio(&e) } return }
        togli("occupata");
        match r { Ok(v) => dopo(a, v), Err(e) => { scrivi("errore", e.spiega()); a.sbaglio(&e) } }
        if questa() == dove { ridisegna(a) }
    });
}
pub fn occupata() -> bool { c_e("occupata") }
pub fn chiudi(a: &Rc<App>) { S.with_borrow_mut(|s| { let giro = s.giro + 1; *s = Stato { giro, ..Default::default() } }); a.f.set_foglio_aperto(false) }

/// A row: touched it does `tocco`; at its right, small buttons.
#[derive(Default)]
pub struct Voce { pub icona: &'static str, pub tinta: Option<Color>, pub testo: String, pub nota: String, pub valore: String, tocco: Option<Fa>, azioni: Vec<(&'static str, String, Fa)> }
impl Voce {
    pub fn di(testo: impl Into<String>) -> Self { Voce { testo: testo.into(), ..Default::default() } }
    pub fn icona(mut self, i: &'static str) -> Self { self.icona = i; self }
    pub fn tinta(mut self, c: Color) -> Self { self.tinta = Some(c); self }
    pub fn nota(mut self, t: impl Into<String>) -> Self { self.nota = t.into(); self }
    pub fn valore(mut self, t: impl Into<String>) -> Self { self.valore = t.into(); self }
    pub fn tocco(mut self, f: impl Fn(&Rc<App>) + 'static) -> Self { self.tocco = Some(Rc::new(move |a, _, _| f(a))); self }
    /// With an icon, or without it (""): then the name is written on the button.
    pub fn con(self, icona: &'static str, nota: impl Into<String>, f: impl Fn(&Rc<App>) + 'static) -> Self { self.con_menu(icona, nota, move |a, _| f(a)) }
    pub fn con_menu(mut self, icona: &'static str, nota: impl Into<String>, f: impl Fn(&Rc<App>, Punto) + 'static) -> Self { self.azioni.push((icona, nota.into(), Rc::new(move |a, _, p| f(a, p)))); self }
}

fn modello<T: Clone + 'static>(l: Vec<T>) -> ModelRc<T> { ModelRc::new(VecModel::from(l)) }
#[derive(Default)]
pub struct Carta { titolo: String, largo: bool, attesa: bool, indietro: Option<Rc<dyn Fn(&Rc<App>)>>, schede: Vec<Vec<Pezzo>>, sopra: Vec<Pezzo>, piede: Vec<Pezzo>, fai: HashMap<String, Fa>, campi: Vec<(String, String)>, quanti: usize }
impl Carta {
    pub fn nuova(titolo: impl Into<String>) -> Self { Carta { titolo: titolo.into(), ..Default::default() } }
    pub fn larga(mut self) -> Self { self.largo = true; self }
    pub fn attesa(mut self, si: bool) -> Self { self.attesa = si; self }
    /// Goes back there instead of closing.
    pub fn indietro(mut self, f: impl Fn(&Rc<App>) + 'static) -> Self { self.indietro = Some(Rc::new(f)); self }
    fn id(&mut self, f: Fa) -> String { self.quanti += 1; let id = format!("#{}", self.quanti); self.fai.insert(id.clone(), f); id }
    fn metti(&mut self, p: Pezzo) -> &mut Self { if self.schede.is_empty() { self.schede.push(vec![]) } self.schede.last_mut().unwrap().push(p); self }
    /// From here on, another card.
    pub fn scheda(&mut self) -> &mut Self { if self.schede.last().is_none_or(|s| !s.is_empty()) { self.schede.push(vec![]) } self }
    fn scritta(&mut self, tipo: &str, t: impl Into<String>) -> &mut Self { let t: String = t.into(); if t.is_empty() { return self } self.metti(Pezzo { tipo: tipo.into(), testo: t.into(), ..Default::default() }) }
    pub fn titolo(&mut self, t: impl Into<String>) -> &mut Self { self.scritta("titolo", t) }
    pub fn testo(&mut self, t: impl Into<String>) -> &mut Self { self.scritta("testo", t) }
    pub fn errore(&mut self, t: impl Into<String>) -> &mut Self { self.scritta("errore", t) }
    /// Whatever the server refused last on this page.
    pub fn sbagli(&mut self) -> &mut Self { let t = v("errore"); self.errore(t) }
    fn campo_di(&mut self, tipo: &str, k: &str, nome: String, vuoto: String, ora: &str, invio: Option<Fa>) -> &mut Self {
        self.campi.push((k.into(), ora.into()));
        let valore = if c_e(k) { v(k) } else { ora.to_string() };
        if let Some(f) = invio { self.fai.insert(format!("{k}/invio"), f); }
        self.metti(Pezzo { tipo: tipo.into(), id: k.into(), testo: nome.into(), nota: vuoto.into(), valore: valore.into(), ..Default::default() })
    }
    /// `ora` is what it holds until something is typed; it's read with `v(k)`.
    pub fn campo(&mut self, k: &str, nome: impl Into<String>, vuoto: impl Into<String>, ora: &str) -> &mut Self { self.campo_di("campo", k, nome.into(), vuoto.into(), ora, None) }
    pub fn campo_invio(&mut self, k: &str, nome: impl Into<String>, vuoto: impl Into<String>, ora: &str, f: impl Fn(&Rc<App>) + 'static) -> &mut Self { self.campo_di("campo", k, nome.into(), vuoto.into(), ora, Some(Rc::new(move |a, _, _| f(a)))) }
    pub fn segreto(&mut self, k: &str, nome: impl Into<String>, vuoto: impl Into<String>) -> &mut Self { self.campo_di("segreto", k, nome.into(), vuoto.into(), "", None) }
    pub fn area(&mut self, k: &str, nome: impl Into<String>, ora: &str) -> &mut Self { self.campo_di("area", k, nome.into(), String::new(), ora, None) }
    pub fn si(&mut self, t: impl Into<String>, nota: impl Into<String>, ora: bool, f: impl Fn(&Rc<App>, bool) + 'static) -> &mut Self {
        let id = self.id(Rc::new(move |a, _, _| f(a, !ora)));
        self.metti(Pezzo { tipo: "si".into(), id: id.into(), testo: t.into().into(), nota: nota.into().into(), segno: ora, ..Default::default() })
    }
    /// One among a few: key and name.
    pub fn scelta(&mut self, t: impl Into<String>, voci: Vec<(String, String)>, ora: &str, f: impl Fn(&Rc<App>, &str) + 'static) -> &mut Self {
        let valore = voci.iter().find(|x| x.0 == ora).map_or_else(|| ora.to_string(), |x| x.1.clone());
        let (ora, f) = (ora.to_string(), Rc::new(f));
        let id = self.id(Rc::new(move |a, _, (x, y)| { let f = f.clone(); a.apri_menu(x, y, voci.iter().map(|(k, n)| VoceSopra { segno: *k == ora, ..voce(k, "", n.clone()) }).collect(), move |a, k| f(a, k)) }));
        self.metti(Pezzo { tipo: "scelta".into(), id: id.into(), testo: t.into().into(), valore: valore.into(), ..Default::default() })
    }
    pub fn voce(&mut self, r: Voce) -> &mut Self {
        let tocca = r.tocco.is_some();
        let id = self.id(r.tocco.unwrap_or_else(|| Rc::new(|_, _, _| {})));
        let azioni = r.azioni.into_iter().enumerate().map(|(n, (i, t, f))| { let k = n.to_string(); self.fai.insert(format!("{id}/{k}"), f); Azione { id: k.into(), icona: i.into(), nota: t.into() } }).collect();
        self.metti(Pezzo { tipo: "riga".into(), id: id.into(), icona: r.icona.into(), testo: r.testo.into(), nota: r.nota.into(), valore: r.valore.into(), segno: tocca, spento: occupata(), tinta: r.tinta.unwrap_or(Color::from_argb_encoded(0)), azioni: modello(azioni), ..Default::default() })
    }
    fn bottone(&mut self, tipo: &str, icona: &str, t: String, si: bool, f: impl Fn(&Rc<App>, Punto) + 'static) -> Pezzo { let id = self.id(Rc::new(move |a, _, p| f(a, p))); Pezzo { tipo: tipo.into(), id: id.into(), icona: icona.into(), testo: t.into(), spento: !si, ..Default::default() } }
    /// `tipo`: "tasto" the main one, "tasto2", "rosso".
    pub fn tasto(&mut self, tipo: &str, icona: &str, t: impl Into<String>, f: impl Fn(&Rc<App>) + 'static) -> &mut Self { let p = self.bottone(tipo, icona, t.into(), !occupata(), move |a, _| f(a)); self.metti(p) }
    pub fn tasto_menu(&mut self, tipo: &str, icona: &str, t: impl Into<String>, f: impl Fn(&Rc<App>, Punto) + 'static) -> &mut Self { let p = self.bottone(tipo, icona, t.into(), !occupata(), f); self.metti(p) }
    pub fn sotto(&mut self, tipo: &str, icona: &str, t: impl Into<String>, f: impl Fn(&Rc<App>) + 'static) -> &mut Self { let p = self.bottone(tipo, icona, t.into(), !occupata(), move |a, _| f(a)); self.piede.push(p); self }
    pub fn sotto_menu(&mut self, tipo: &str, icona: &str, t: impl Into<String>, f: impl Fn(&Rc<App>, Punto) + 'static) -> &mut Self { let p = self.bottone(tipo, icona, t.into(), !occupata(), f); self.piede.push(p); self }
    /// At the top right: written, or only the icon with its name.
    pub fn sopra(&mut self, tipo: &str, icona: &str, t: impl Into<String>, scritto: bool, f: impl Fn(&Rc<App>, Punto) + 'static) -> &mut Self {
        let t: String = t.into();
        let p = self.bottone(tipo, icona, if scritto { t.clone() } else { String::new() }, true, f);
        self.sopra.push(Pezzo { nota: t.into(), ..p }); self
    }
    /// Something to copy as it is: a code, an address.
    pub fn copia(&mut self, t: impl Into<String>) -> &mut Self {
        let t: String = t.into();
        let id = { let t = t.clone(); self.id(Rc::new(move |a, _, _| { a.f.invoke_copia(t.as_str().into()); a.di(&tr!("Copiato")) })) };
        self.metti(Pezzo { tipo: "copia".into(), id: id.into(), testo: t.into(), ..Default::default() })
    }
    /// An address as a square code, to be framed with the phone.
    pub fn quadretto(&mut self, t: &str) -> &mut Self {
        let Ok(q) = qrcodegen::QrCode::encode_text(t, qrcodegen::QrCodeEcc::Medium) else { return self };
        let n = q.size();
        let mut b = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(n as u32, n as u32);
        for (i, p) in b.make_mut_slice().iter_mut().enumerate() { let c = if q.get_module(i as i32 % n, i as i32 / n) { 0 } else { 255 }; *p = slint::Rgb8Pixel::new(c, c, c) }
        self.metti(Pezzo { tipo: "immagine".into(), immagine: slint::Image::from_rgb8(b), ..Default::default() })
    }
    pub fn schede(&mut self, voci: Vec<String>, ora: usize, f: impl Fn(&Rc<App>, usize) + 'static) -> &mut Self {
        let id = self.id(Rc::new(move |a, k, _| if let Ok(n) = k.parse() { f(a, n) }));
        self.metti(Pezzo { tipo: "schede".into(), id: id.into(), scelto: ora as i32, voci: modello(voci.into_iter().map(Into::into).collect()), ..Default::default() })
    }
    pub fn tinte(&mut self, l: Vec<Color>, ora: Option<usize>, f: impl Fn(&Rc<App>, usize) + 'static) -> &mut Self {
        let id = self.id(Rc::new(move |a, k, _| if let Ok(n) = k.parse() { f(a, n) }));
        self.metti(Pezzo { tipo: "tinte".into(), id: id.into(), scelto: ora.map_or(-1, |n| n as i32), tinte: modello(l), ..Default::default() })
    }
    /// The month or the week; what is touched there arrives as "giorno", "evento", "ora", "nuovo" and its value.
    pub fn griglia(&mut self, tipo: &str, f: impl Fn(&Rc<App>, &str, &str) + 'static) -> &mut Self {
        let f = Rc::new(f);
        for k in ["giorno", "evento", "ora", "nuovo"] { let f = f.clone(); self.fai.insert(k.into(), Rc::new(move |a, x, _| f(a, k, x))); }
        self.metti(Pezzo { tipo: tipo.into(), ..Default::default() })
    }
    /// `nome`: with the same name it's the same page drawn again; with another one, what was typed goes away.
    pub fn mostra(self, a: &Rc<App>, nome: &str) {
        S.with_borrow_mut(|s| {
            if s.nome != nome { let vecchi = (nome.split('/').next() == s.nome.split('/').next()).then(|| std::mem::take(&mut s.dati)); *s = Stato { nome: nome.into(), giro: s.giro + 1, dati: vecchi.unwrap_or_default(), ..Default::default() } }
            for (k, ora) in self.campi { s.scritto.entry(k).or_insert(ora); }
            s.fai = self.fai; s.chiudi = self.indietro.clone();
        });
        let f = &a.f;
        f.set_foglio_titolo(self.titolo.into()); f.set_foglio_largo(self.largo); f.set_foglio_attesa(self.attesa || occupata()); f.set_foglio_indietro(self.indietro.is_some());
        f.set_foglio_sopra(modello(self.sopra)); f.set_foglio_piede(modello(self.piede));
        f.set_foglio_schede(modello(self.schede.into_iter().filter(|s| !s.is_empty()).map(|s| Scheda { pezzi: modello(s) }).collect()));
        f.set_foglio_giro(questa().1); f.set_foglio_aperto(true);
    }
}
/// The page on the screen, "" if there is none.
pub fn nome(a: &App) -> String { if a.f.get_foglio_aperto() { S.with_borrow(|s| s.nome.clone()) } else { String::new() } }
/// Starts a page: before the first drawing nothing of the one before must be left.
pub fn apri(a: &Rc<App>, nome: &str) { S.with_borrow_mut(|s| { let giro = s.giro + 1; *s = Stato { nome: nome.into(), giro, ..Default::default() } }); a.f.set_menu_aperto(false) }

// ---- what the window says ----
/// `id` alone, or "id/azione" when the piece has more than one.
pub fn tocco(a: &Rc<App>, id: &str, azione: &str, p: Punto) {
    let f = S.with_borrow(|s| s.fai.get(&format!("{id}/{azione}")).or_else(|| s.fai.get(id)).cloned());
    if let Some(f) = f { f(a, azione, p) }
}
pub fn indietro(a: &Rc<App>) { let f = S.with_borrow(|s| s.chiudi.clone()); match f { Some(f) => f(a), None => chiudi(a) } }

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn quel_che_si_scrive() {
        scrivi("nome", "Ada"); metti("lista", serde_json::json!([1, 2]));
        assert!(c_e("nome") && v("nome") == "Ada" && v("altro").is_empty() && lista(&dato("lista").unwrap()).len() == 2);
        arrivato("lista", Err(crate::api::Errore::Lento));
        assert!(!v("errore lista").is_empty());
        arrivato("lista", Ok(Value::Null));
        assert!(!c_e("errore lista") && dato("lista") == Some(Value::Null));
        togli("nome"); assert!(!c_e("nome"));
    }
    #[test]
    fn schede_e_pezzi() {
        let mut c = Carta::nuova("Prova");
        c.scheda(); c.titolo("Uno").testo("").campo("k", "Nome", "", "x"); c.scheda(); c.scheda(); c.voce(Voce::di("riga").con("i_chiudi", "Togli", |_| {}));
        assert_eq!(c.schede.iter().map(|s| s.len()).collect::<Vec<_>>(), [2, 1]);
        assert_eq!((c.schede[0][1].valore.as_str(), c.schede[1][0].id.as_str(), c.schede[1][0].segno), ("x", "#1", false));
        assert!(c.fai.contains_key("#1") && c.fai.contains_key("#1/0"));
    }
}

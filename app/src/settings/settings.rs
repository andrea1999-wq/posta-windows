//! The settings. Those of Posta live on the server and apply everywhere; those under "Questo computer" stay here.
use crate::{update, popups, app::App, sections, sounds, startup, store, notices, lock, site_sign_in, sheet::{self, Card, Entry, c_e, datum, list, put, n, s, write_down, remove, v}, security as sic, state, store::WIDTHS, themes, tray, users as people};
use serde_json::{Value, json};
use slint::Color;
use std::rc::Rc;

pub fn open(a: &Rc<App>, which: &str) {
    let k = sections::find(which).id;
    let before = sheet::label(a);
    sheet::slide(a, &format!("impostazioni/{k}"), before.strip_prefix("impostazioni/").map_or(0, |b| sections::way(b, k)));
    let ask = |l: &[(&str, &'static str)], redraw: fn(&Rc<App>)| for (via, k) in l { sheet::ask(a, via, k, redraw) };
    match k {
        "aspetto" => look(a), "elenco" => list_look(a), "avvisi" => notices_tab(a), "calendario" => crate::alerts::open(a), "firme" => crate::signatures::open(a), "risposte" => crate::replies::open(a), "trasferimenti" => crate::transfer::open(a), "computer" => computer(a),
        "lettura" => { reading(a); ask(&[("api/pixel-allowed", "permessi"), ("api/image-domains", "domini")], reading) }
        "scrittura" => { writing(a); ask(&[("api/drives", "dischi")], writing) }
        "filtri" => { filters(a); ask(&[("api/spam", "spam"), ("api/topics", "argomenti"), ("api/star-rules", "regole")], filters) }
        "sicurezza" => { security(a); sic::ask(a) }
        "assistenti" => { assistants(a); sic::ask_assistants(a) }
        "utenti" => { users(a); people::ask(a) }
        _ => { sign_ins(a); if is_manager(a) { sic::ask_sign_ins(a) } }
    }
}
fn pref(a: &App, k: &str) -> Value { a.p.borrow().preference(k).clone() }
fn is_manager(a: &App) -> bool { a.p.borrow().io["manager"] == true }
pub fn card(a: &App, k: &'static str) -> Card {
    // An older server doesn't say the role, and has no users to manage.
    let (manager, with_users) = (is_manager(a), a.p.borrow().io["role"].is_string());
    let has = sections::Has { manager, users: with_users, alerts: pref(a, "calendarAlerts").is_object(), signatures: crate::choose::known(a), transfers: crate::state::has(a.p.borrow().io["version"].as_str().unwrap_or(""), (1, 26), (0, 40)), answers: crate::waiting::known(a) };
    let l: Vec<&sections::Section> = sections::ALL.iter().filter(|x| sections::shown(x.id, &has)).collect();
    let mut c = Card::new(tr!("Impostazioni"));
    let ids: Vec<&'static str> = l.iter().map(|x| x.id).collect();
    let tabs = l.iter().map(|x| {
        let mut t = sections::tab(x);
        if x.id == "accessi" && !manager { t.hint = tr!("La versione che hai e come aggiornarla").into() }
        t
    });
    c.sections(tabs.collect(), ids.iter().position(|x| *x == k).unwrap_or(0), move |a, i| if let Some(q) = ids.get(i) && *q != k { open(a, q) });
    c
}
pub fn show(c: Card, a: &Rc<App>, k: &str) { c.show(a, &format!("impostazioni/{k}")) }
/// A setting of Posta, on or off; an older server may not have it.
fn yes(a: &App, c: &mut Card, t: String, hint: String, k: &'static str, redraw: fn(&Rc<App>)) { let x = pref(a, k); if !x.is_null() { c.yes(t, hint, x == true, move |a, yes| a.set_preference(k, yes.into(), redraw)); } }
fn between(a: &App, c: &mut Card, t: String, k: &'static str, entries: Vec<(Value, String)>, redraw: fn(&Rc<App>)) {
    let key = |v: &Value| v.as_str().map_or_else(|| v.to_string(), Into::into);
    let l = entries.iter().map(|(v, n)| (key(v), n.clone())).collect();
    c.chosen(t, l, &key(&pref(a, k)), move |a, chosen| if let Some((v, _)) = entries.iter().find(|x| key(&x.0) == chosen) { a.set_preference(k, v.clone(), redraw) });
}

fn percent() -> Vec<(String, String)> { (80..=130).step_by(5).map(|x| (x.to_string(), format!("{x}%"))).collect() }
/// Something of this computer only: kept, and shown at once.
fn arrange(a: &Rc<App>, f: impl FnOnce(&mut crate::store::Settings)) { a.store.change(f); a.arrange(); a.colors(); if sheet::here("impostazioni/elenco") { list_look(a) } else { look(a) } }
fn look(a: &Rc<App>) {
    let mut c = card(a, "aspetto");
    c.tab();
    between(a, &mut c, tr!("Tema"), "theme", std::iter::once("system").chain(themes::THEMES.iter().map(|t| t.id)).map(|id| (id.into(), themes::label(id))).collect(), look);
    c.heading(tr!("Colore"));
    let (now, i) = (pref(a, "accent"), a.store.load());
    c.tints(themes::TINTS.iter().map(|t| themes::rgb(t.1)).collect::<Vec<Color>>(), themes::TINTS.iter().position(|t| now == t.0 && !i.pc_tint), |a, n| a.choose_tint(n, look));
    if cfg!(windows) { c.yes(tr!("Usa il colore di Windows"), tr!("Al posto di quello scelto qui sopra, e lo segue quando lo cambi. Solo su questo computer."), i.pc_tint, |a, yes| { a.store.change(|i| i.pc_tint = yes); a.colors(); look(a) }); }
    between(a, &mut c, tr!("Lingua"), "language", vec![(Value::Null, tr!("Come il dispositivo")), ("it".into(), "Italiano".into()), ("en".into(), "English".into()), ("de".into(), "Deutsch".into())], look);
    c.tab(); c.heading(tr!("Dimensioni"));
    c.chosen(tr!("Dimensione dell’interfaccia"), percent(), &i.interface.to_string(), |a, k| arrange(a, |i| i.interface = k.parse().unwrap_or(100)));
    c.caption(tr!("Rimpicciolisce o ingrandisce tutto insieme: icone, spazi e testo. Solo su questo dispositivo."));
    c.chosen(tr!("Dimensione del testo delle mail"), percent(), &i.zoom.to_string(), |a, k| arrange(a, |i| i.zoom = k.parse().unwrap_or(100)));
    c.tab(); c.heading(tr!("Larghezza dei riquadri"));
    c.caption(if (i.menu_width, i.list_width) == WIDTHS { tr!("Menu ed elenco sono già alla larghezza di serie. Per cambiarla trascina il loro bordo.") } else { tr!("Trascina il bordo fra menu, elenco e messaggio. Vale solo su questo dispositivo.") });
    c.icon_button("tasto2", "", tr!("Rimetti le larghezze di serie"), usual_widths);
    show(c, a, "aspetto");
}
/// The settings cover the panes: it is said, or it would look as if nothing happened.
pub fn usual_widths(a: &Rc<App>) {
    let already = { let i = a.store.load(); (i.menu_width, i.list_width) == WIDTHS };
    arrange(a, |i| (i.menu_width, i.list_width) = WIDTHS);
    a.of(&if already { tr!("Menu ed elenco sono già alla larghezza di serie. Per cambiarla trascina il loro bordo.") } else { tr!("Fatto: menu ed elenco sono tornati alla larghezza di serie.") });
}
fn list_look(a: &Rc<App>) {
    let (mut c, i) = (card(a, "elenco"), a.store.load());
    c.tab();
    c.chosen(tr!("Righe di anteprima nell'elenco"), (0..=5).map(|n| (n.to_string(), if n == 0 { tr!("Nessuna") } else { n.to_string() })).collect(), &i.preview_lines.to_string(), |a, k| arrange(a, |i| i.preview_lines = k.parse().unwrap_or(1)));
    yes(a, &mut c, tr!("Foto dei mittenti"), tr!("Il server le cerca su Gravatar, Libravatar, DuckDuckGo o sul sito del mittente: quei servizi vedono di chi si chiede la foto, mai il tuo indirizzo IP. Spenta, si vedono le iniziali."), "contactPhotos", list_look);
    between(a, &mut c, tr!("Messaggi per pagina"), "pageSize", [25, 50, 100].iter().map(|n| ((*n).into(), n.to_string())).collect(), list_look);
    c.tab(); c.heading(tr!("Disposizione"));
    c.chosen(tr!("Colonne"), vec![("3".into(), tr!("Tre colonne")), ("2".into(), tr!("Due colonne"))], if i.two_columns { "2" } else { "3" }, |a, k| { a.hide_list(false); arrange(a, |i| i.two_columns = k == "2") });
    c.caption(tr!("Con due colonne la mail aperta prende il posto dell'elenco: chiudendola torni lì. Con tre, un tasto accanto al titolo nasconde l'elenco per il momento. In una finestra stretta succede da sé."));
    c.chosen(tr!("Voci comuni del menu"), vec![("0".into(), tr!("Sopra le caselle")), ("1".into(), tr!("Sotto le caselle"))], if i.menu_below { "1" } else { "0" }, |a, k| arrange(a, |i| i.menu_below = k == "1"));
    c.caption(tr!("Dove stanno Tutte le caselle, Contrassegnate e le altre voci comuni, solo su questo dispositivo."));
    show(c, a, "elenco");
}

// ---- mail ----

fn waiting(n: i64) -> String { match n { 0 => tr!("Non aspettare: parte subito"), 60 => tr!("1 minuto"), n if n < 60 => tr!("{0} secondi", n), n => tr!("{0} minuti", n / 60) } }
fn spots() -> Vec<(String, String)> { vec![("any".into(), tr!("Oggetto o testo")), ("subject".into(), tr!("Oggetto")), ("text".into(), tr!("Testo")), ("from".into(), tr!("Mittente"))] }
/// "Oggetto: fattura e Mittente: @example.com".
fn descrivi(r: &Value) -> String {
    let p = spots();
    list(&r["conditions"]).iter().map(|c| format!("{}: “{}”", p.iter().find(|x| x.0 == s(c, "in")).map_or("", |x| x.1.as_str()), s(c, "words"))).collect::<Vec<_>>().join(&if r["all"] == true { tr!(" e ") } else { tr!(" oppure ") })
}
fn rule(place: &str, words: &str) -> Value { json!({"all": true, "conditions": [{"in": place, "words": words.trim()}]}) }
pub fn reading(a: &Rc<App>) {
    let (mut c, i) = (card(a, "lettura"), a.store.load());
    c.mistakes(); c.tab();
    yes(a, &mut c, tr!("Segna come letti i messaggi aperti"), String::new(), "markReadOnOpen", reading);
    c.tab();
    yes(a, &mut c, tr!("Mostra sempre le immagini"), tr!("Le immagini esterne si vedono appena apri un messaggio, senza chiedere. Restano bloccate nello spam, nel cestino e quando il mittente sembra falso."), "alwaysShowImages", reading);
    if pref(a, "alwaysShowImages") == true { yes(a, &mut c, tr!("Per tutte le mail, senza eccezioni"), tr!("Anche nello spam, nel cestino e quando il mittente sembra falso. Chi manda spam può capire che il tuo indirizzo è attivo. I pixel di tracciamento restano bloccati, se lo hai scelto qui sotto."), "imagesEverywhere", reading); }
    yes(a, &mut c, tr!("Blocca i pixel di tracciamento degli altri"), tr!("Le immagini invisibili di Amazon, Google, Mailchimp e simili non si scaricano mai, nemmeno quando mostri le immagini."), "blockTrackers", reading);
    if pref(a, "blockTrackers") == true { removable_list(&mut c, tr!("Possono sapere quando apri i loro messaggi"), "permessi", "api/pixel-allowed"); }
    if pref(a, "alwaysShowImages") != true {
        c.tab(); c.heading(tr!("Mostra sempre le immagini di"));
        let l = list(&datum("domini").unwrap_or_default());
        if l.is_empty() && datum("domini").is_some() { c.caption(tr!("Nessuno: le immagini restano bloccate finché non le chiedi tu.")); }
        for d in &l { let (t, k) = (s(d, "display").to_string(), s(d, "domain").to_string()); c.entry(Entry::of(&t).with("i_close", tr!("Togli {0}", t), move |a| sheet::submit(a, "DELETE", format!("api/image-domains/{}", crate::api::q(&k)), Value::Null, reading, |_, v| put("domini", v)))); }
        let add = |a: &Rc<App>| { let d = v("dominio").trim().to_string(); if !d.is_empty() { sheet::submit(a, "POST", "api/image-domains".into(), json!({"domain": d}), reading, |_, v| { put("domini", v); remove("dominio") }) } };
        c.field_submit("dominio", "", "example.com", "", add).icon_button("tasto2", "i_plus", tr!("Aggiungi"), add).caption(tr!("Vale anche per i sottodomini, mai per i messaggi che falliscono il controllo del mittente (DMARC)."));
    }
    crate::offline::push(a, &mut c);
    c.tab(); c.heading(tr!("Salva gli allegati in")).caption(i.folder.clone().unwrap_or_else(crate::file::downloads).display().to_string());
    c.icon_button("tasto2", "i_folder", tr!("Scegli la cartella…"), |a| a.run(async { Ok(rfd::AsyncFileDialog::new().pick_folder().await.map(|f| f.path().to_path_buf())) }, |a, r| if let Ok(Some(d)) = r { a.store.change(|i| i.folder = Some(d)); if sheet::here("impostazioni/lettura") { reading(a) } }));
    if i.folder.is_some() { c.icon_button("tasto2", "", tr!("Torna a Download"), |a| { a.store.change(|i| i.folder = None); reading(a) }); }
    c.caption(tr!("Solo su questo computer. “Scarica tutti” ci crea una cartella con l’oggetto della mail."));
    c.tab(); c.yes(tr!("Leggi i PDF dentro Posta"), tr!("Spento, un clic li apre con il programma predefinito."), i.pdf_inside, |a, yes| { a.store.change(|i| i.pdf_inside = yes); reading(a) });
    c.tab(); c.heading(tr!("Apri da soli, appena scaricati"));
    c.yes("PDF", "", i.open_pdf, |a, yes| { a.store.change(|i| i.open_pdf = yes); reading(a) });
    c.yes(tr!("Word, Excel, PowerPoint, Visio e simili"), "", i.open_office, |a, yes| { a.store.change(|i| i.open_office = yes); reading(a) });
    c.yes(tr!("Programmi e app"), tr!("Un allegato può essere pericoloso: lascia spento se non sei sicuro."), i.open_programs, |a, yes| { a.store.change(|i| i.open_programs = yes); reading(a) });
    c.yes(tr!("Archivi (.zip, .rar e simili)"), "", i.open_archives, |a, yes| { a.store.change(|i| i.open_archives = yes); reading(a) });
    c.caption(tr!("Si aprono con il programma predefinito. Dallo spam non si apre mai niente da solo."));
    show(c, a, "lettura");
}
fn writing(a: &Rc<App>) {
    let mut c = card(a, "scrittura");
    c.mistakes(); if !crate::choose::known(a) { signatures(a, &mut c) } c.tab();
    let now = pref(a, "undoSendSeconds").as_i64().unwrap_or(10);
    let mut l = vec![0, 5, 10, 20, 30, 40, 50, 60, 120, 300, 600, now]; l.sort(); l.dedup();
    between(a, &mut c, tr!("Dopo “Invia” aspetta"), "undoSendSeconds", l.into_iter().map(|n| (n.into(), waiting(n))).collect(), writing);
    c.caption(tr!("Finché non parte puoi fermare il messaggio con “Annulla” o da “In uscita”. Parte anche se chiudi Posta."));
    yes(a, &mut c, tr!("“Invia” chiede del pixel di lettura"), tr!("Se è spento il messaggio parte subito, senza pixel. Per metterlo c’è l’occhio in basso, accanto ad “Allega file”."), "askTracking", writing);
    drives(&mut c);
    show(c, a, "scrittura");
}
fn filters(a: &Rc<App>) {
    let mut c = card(a, "filtri");
    c.mistakes(); c.tab();
    yes(a, &mut c, tr!("Posta smart"), tr!("Divide la posta nuova in Persone, Notifiche e Newsletter. Il gruppo di un mittente si corregge dal messaggio aperto."), "smartInbox", filters);
    spam(a, &mut c); topics(&mut c); stars(&mut c);
    show(c, a, "filtri");
}
fn removable_list(c: &mut Card, heading: String, k: &'static str, via: &'static str) {
    let l = list(&datum(k).unwrap_or_default());
    if l.is_empty() { return }
    c.tab(); c.heading(heading);
    for x in l { let t = x.as_str().unwrap_or("").to_string(); c.entry(Entry::of(&t).with("i_close", tr!("Togli {0}", t), move |a| sheet::submit(a, "DELETE", format!("{via}/{}", crate::api::q(&t)), Value::Null, reading, move |_, v| put(k, v)))); }
}
fn spam(a: &App, c: &mut Card) {
    if pref(a, "spamFilter").is_null() { return }
    c.tab();
    yes(a, c, tr!("Avvisami se un messaggio sembra spam"), tr!("Impara da ciò che segni con “È spam” e “Non è spam”. Il messaggio resta in arrivo: decidi tu."), "spamFilter", filters);
    let Some(j) = datum("spam").filter(|_| pref(a, "spamFilter") == true) else { return };
    c.caption(std::iter::once(tr!("Messaggi imparati: {0} di spam, {1} buoni. Per riconoscere le parole ne servono almeno 10 e 10.", n(&j, "spam"), n(&j, "ham"))).chain(list(&j["errors"]).iter().map(|e| s(e, "error").to_string())).collect::<Vec<_>>().join(" "));
    c.icon_button("tasto2", "", if sheet::busy() { tr!("Un momento…") } else { tr!("Impara dalla posta che ho già") }, |a| sheet::submit(a, "POST", "api/spam/learn".into(), Value::Null, filters, |a, v| { put("spam", v); a.refresh() }));
    if n(&j, "spam") + n(&j, "ham") > 0 { c.icon_button("tasto2", "", tr!("Dimentica tutto"), |a| a.ask(&tr!("Dimentica tutto"), &tr!("Dimenticare tutto quello che il filtro ha imparato?"), &tr!("Dimentica tutto"), true, |a| sheet::submit(a, "DELETE", "api/spam".into(), Value::Null, filters, |a, v| { put("spam", v); a.refresh() }))); }
}
fn topics_request(a: &Rc<App>, method: &'static str, via: String, body: Value) { sheet::submit(a, method, format!("api/topics{via}"), body, filters, |a, v| { put("argomenti", v); for k in ["categoria", "nome categoria", "dove categoria", "parole categoria"] { remove(k) } remove("regole categoria"); a.folders(); a.refresh() }) }
fn topics(c: &mut Card) {
    let Some(j) = datum("argomenti").filter(|j| j["available"] == true) else { return };
    let lit = j["on"] == true;
    c.tab(); c.yes(tr!("Dividi le mail in categorie"), tr!("Lavoro, acquisti, banca, bollette… Le mail restano dove sono: le categorie sono un altro modo di vederle, nel menu. Il server impara dalle tue mail e dalle tue correzioni, e niente esce da lì."), lit, |a, yes| topics_request(a, "PUT", "/settings".into(), json!({"on": yes})));
    if !lit { return }
    if j["preparing"] == true { c.caption(tr!("Sto leggendo le mail per dividerle: fra poco compaiono anche i numeri.")); }
    for t in list(&j["topics"]) {
        let (id, label, hidden) = (s(&t, "id").to_string(), s(&t, "name").to_string(), t["hidden"] == true);
        if v("categoria") == id { category_form(c, id); continue }
        let mut r = Entry::of(&label).glyph(state::topic_icon(&id)); if n(&t, "total") > 0 { r = r.value(crate::more::number(n(&t, "total"))) }
        let (i1, i2, i3) = (crate::api::q(&id), id.clone(), crate::api::q(&id));
        let rules = t["rules"].clone(); let n2 = label.clone();
        c.entry(r.with(if hidden { "i_eye_off" } else { "i_eye" }, if hidden { tr!("Mostra nel menu") } else { tr!("Nascondi dal menu") }, move |a| topics_request(a, "PUT", format!("/{i1}/menu"), json!({"on": hidden})))
            .with("i_write", tr!("Modifica"), move |a| { write_down("categoria", &i2); write_down("nome categoria", &n2); put("regole categoria", if rules.is_array() { rules.clone() } else { json!([]) }); remove("parole categoria"); filters(a) })
            .with("i_delete", tr!("Elimina"), move |a| { let id = i3.clone(); a.ask(&tr!("Eliminare la categoria “{0}”?", label), &tr!("Le mail non si toccano: restano nelle loro cartelle."), &tr!("Elimina"), true, move |a| topics_request(a, "DELETE", format!("/{id}"), Value::Null)) }));
    }
    if v("categoria") == "nuova" { category_form(c, String::new()) } else { c.icon_button("tasto2", "i_plus", tr!("Aggiungi una categoria"), |a| { write_down("categoria", "nuova"); write_down("nome categoria", ""); put("regole categoria", json!([])); remove("parole categoria"); filters(a) }); }
    if n(&j, "removed") > 0 { c.icon_button("tasto2", "", tr!("Rimetti quelle di serie"), |a| topics_request(a, "POST", "/defaults".into(), Value::Null)); }
    let l = list(&j["suggestions"]);
    if !l.is_empty() { c.caption(tr!("Scrivono spesso e non sono in nessuna categoria:")); }
    for p in l { let (label, words) = (s(&p, "name").to_string(), s(&p, "words").to_string()); c.entry(Entry::of(&label).hint(&words).with("i_plus", tr!("Aggiungi una categoria"), move |a| topics_request(a, "POST", String::new(), json!({"name": label, "rules": [rule("from", &words)]})))); }
}
/// Name and rules of a category, new (empty id) or already there.
fn category_form(c: &mut Card, id: String) {
    c.field("nome categoria", tr!("Nome della categoria"), "", "");
    for (i, r) in list(&datum("regole categoria").unwrap_or_default()).iter().enumerate() { c.entry(Entry::of(descrivi(r)).with("i_close", tr!("Togli questa regola"), move |a| { let mut l = list(&datum("regole categoria").unwrap_or_default()); if i < l.len() { l.remove(i); } put("regole categoria", l.into()); filters(a) })); }
    let place = if c_e("dove categoria") { v("dove categoria") } else { "any".into() };
    c.caption(tr!("Regola precisa, se vuoi: le mail con queste parole vanno sempre qui.")).chosen(tr!("Dove cercare"), spots(), &place, |a, k| { write_down("dove categoria", k); filters(a) }).field("parole categoria", tr!("Parola o frase"), "", "");
    // What is still being typed counts too.
    let all_ones = move || { let mut l = list(&datum("regole categoria").unwrap_or_default()); if v("parole categoria").trim().chars().count() >= 2 { l.push(rule(&place, &v("parole categoria"))) } l };
    { let all_ones = all_ones.clone(); c.icon_button("tasto2", "i_plus", tr!("Un’altra regola"), move |a| { put("regole categoria", all_ones().into()); remove("parole categoria"); filters(a) }); }
    c.icon_button("tasto", "", tr!("Salva"), move |a| { let label = v("nome categoria").trim().to_string(); if label.is_empty() { return a.of(&tr!("Dai un nome alla categoria.")) } let (m, via) = if id.is_empty() { ("POST", String::new()) } else { ("PUT", format!("/{}", crate::api::q(&id))) }; topics_request(a, m, via, json!({"name": label, "rules": all_ones()})) });
    c.icon_button("tasto2", "", tr!("Annulla"), |a| { remove("categoria"); filters(a) });
}
fn word_count() -> usize { v("quante parole").parse().unwrap_or(1) }
fn stars(c: &mut Card) {
    let Some(j) = datum("regole") else { return };
    c.tab(); c.heading(tr!("Contrassegna da sola le mail con queste parole"));
    for r in list(&j) { let id = crate::api::q(s(&r, "id")); c.entry(Entry::of(descrivi(&r)).glyph("i_star").with("i_close", tr!("Togli questa regola"), move |a| sheet::submit(a, "DELETE", format!("api/star-rules/{id}"), Value::Null, filters, |_, v| put("regole", v)))); }
    let count = word_count();
    for i in 0..count {
        let k = format!("dove {i}"); let place = if c_e(&k) { v(&k) } else { "any".into() };
        c.chosen(tr!("Dove cercare"), spots(), &place, move |a, x| { write_down(&k, x); filters(a) });
        c.field(&format!("parola {i}"), "", if place == "from" { "@example.com".into() } else { tr!("Parola o frase") }, "");
    }
    if count > 1 { c.cards(vec![tr!("Ci sono tutte"), tr!("Ne basta una")], c_e("ne basta una") as usize, |a, i| { if i == 1 { write_down("ne basta una", "1") } else { remove("ne basta una") } filters(a) }); }
    c.yes(tr!("Vale anche per le ultime 500 mail di ogni casella"), "", c_e("anche prima"), |a, yes| { if yes { write_down("anche prima", "1") } else { remove("anche prima") } filters(a) });
    if count < 10 { c.icon_button("tasto2", "i_plus", tr!("Un’altra parola"), |a| { write_down("quante parole", (word_count() + 1).to_string()); filters(a) }); }
    c.icon_button("tasto", "", tr!("Salva la regola"), |a| {
        let l: Vec<(String, String)> = (0..word_count()).map(|i| (if c_e(&format!("dove {i}")) { v(&format!("dove {i}")) } else { "any".into() }, v(&format!("parola {i}")).trim().to_string())).filter(|x| !x.1.is_empty()).collect();
        if l.is_empty() || l.iter().any(|x| x.1.chars().count() < 2) { return a.of(&tr!("Scrivi almeno due lettere.")) }
        sheet::submit(a, "POST", "api/star-rules".into(), json!({"all": !c_e("ne basta una"), "existing": c_e("anche prima"), "conditions": l.iter().map(|(d, t)| json!({"in": d, "words": t})).collect::<Vec<_>>()}), filters, |a, r| {
            for i in 0..word_count() { remove(&format!("dove {i}")); remove(&format!("parola {i}")) } remove("quante parole");
            let silent = list(&r["unreachable"]).iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>().join(", ");
            let mut t = if n(&r, "starred") > 0 { tr!("Regola salvata. Mail contrassegnate adesso: {0}.", n(&r, "starred")) } else { tr!("Regola salvata: vale per le mail che arrivano da ora.") };
            if !silent.is_empty() { t += " "; t += &tr!("Queste caselle non hanno risposto: {0}.", silent) }
            put("regole", r["rules"].clone()); a.of(&t); a.refresh();
        });
    });
    c.caption(tr!("Basta l’inizio della parola: “fattur” trova fattura e fatture. Maiuscole e accenti non contano. Se togli la stella a mano, la regola non la rimette."));
}
fn drives(c: &mut Card) {
    let Some(j) = datum("dischi") else { return };
    let (mine, rest) = (list(&j["drives"]), list(&j["available"]));
    if mine.is_empty() && rest.is_empty() { return }
    c.tab(); c.heading(tr!("File troppo grandi per una mail"));
    for x in mine { let (id, label) = (crate::api::q(s(&x, "id")), crate::uploads::drive(s(&x, "kind")).to_string()); c.entry(Entry::of(format!("{label} · {}", s(&x, "email"))).with("", tr!("Scollega"), move |a| { let id = id.clone(); a.ask(&tr!("Scollegare {0}?", label), &tr!("I file già caricati e i loro link restano."), &tr!("Scollega"), true, move |a| sheet::submit(a, "DELETE", format!("api/drives/{id}"), Value::Null, writing, |_, v| put("dischi", v))) })); }
    for who in ["google", "microsoft"] { if rest.iter().any(|x| x == who) {
        if v("disco") == who { site_sign_in::push(c, who, site_sign_in::What::File, json!({"email": "", "displayName": "", "color": ""}), writing, |a, t| { remove("disco"); if let Some(t) = t { a.of(&t) } writing(a); sheet::ask(a, "api/drives", "dischi", writing) }); }
        else { c.icon_button("tasto2", if who == "google" { "i_google" } else { "i_microsoft" }, tr!("Collega {0}", crate::uploads::drive(who)), move |a| { remove("aspetto"); write_down("disco", who); writing(a) }); }
    } }
    c.caption(tr!("Vanno nel tuo spazio e nella mail resta un link di sola lettura. Posta te lo chiede ogni volta, prima di caricare."));
}
fn signatures(a: &App, c: &mut Card) {
    let mailboxes: Vec<(String, String)> = a.p.borrow().mailboxes.iter().map(|c: &state::Mailbox| (c.id.clone(), c.view().to_string())).collect();
    let its = pref(a, "signatures");
    let id = v("firma di");
    c.tab(); c.heading(tr!("Firma"));
    if mailboxes.len() > 1 { let l = std::iter::once((String::new(), tr!("Tutte le caselle"))).chain(mailboxes.iter().map(|(k, n)| (k.clone(), if its[k].is_string() { format!("{n} {}", tr!("(diversa)")) } else { n.clone() }))).collect(); c.chosen(tr!("Casella della firma"), l, &id, |a, k| { write_down("firma di", k); remove("firma"); writing(a) }); }
    let own_one = its[&id].is_string();
    if !id.is_empty() { let (k, all_ones, shared) = (id.clone(), its.clone(), pref(a, "signature")); c.yes(tr!("Firma diversa per questa casella"), "", own_one, move |a, yes| { let mut t = if all_ones.is_object() { all_ones.clone() } else { json!({}) }; if yes { t[&k] = shared.clone() } else if let Some(o) = t.as_object_mut() { o.remove(&k); } remove("firma"); a.set_preference("signatures", t, writing) }); if !own_one { return } }
    let now = if id.is_empty() { pref(a, "signature") } else { its[&id].clone() };
    c.area("firma", "", now.as_str().unwrap_or("")).icon_button("tasto2", "", tr!("Salva"), move |a| {
        let t: Value = v("firma").into();
        let after = |a: &Rc<App>| { a.of(&tr!("Firma salvata")); writing(a) };
        if id.is_empty() { a.set_preference("signature", t, after) } else { let mut l = its.clone(); l[&id] = t; a.set_preference("signatures", l, after) }
    });
}

// ---- notifications and this computer ----

/// Changed from the icon next to the clock: the page, if open, follows.
pub fn notices_changed(a: &Rc<App>) { if crate::sheet::here("impostazioni/avvisi") { notices_tab(a) } }
fn notices_tab(a: &Rc<App>) {
    let mut c = card(a, "avvisi");
    let lit = a.store.load().notices;
    c.tab(); c.heading(tr!("Su questo dispositivo")).yes(tr!("Avvisami della posta nuova"), tr!("Il programma resta collegato al tuo server, anche chiuso accanto all’orologio."), lit, |a, yes| { a.store.change(|i| i.notices = yes); notices::wake(); tray::update(a); notices_tab(a) });
    if lit {
        yes(a, &mut c, tr!("Solo per i messaggi di persone"), String::new(), "notifyPeopleOnly", notices_tab); between(a, &mut c, tr!("Cosa mostrano"), "notificationContent", vec![("preview".into(), tr!("Mittente, oggetto e inizio del messaggio")), ("full".into(), tr!("Mittente e oggetto")), ("minimal".into(), tr!("Con privacy: solo “Nuovo messaggio” e la casella"))], notices_tab);
        mailbox_sounds(a, &mut c);
        how_they_look(a, &mut c);
    }
    show(c, a, "avvisi");
}
fn mailbox_sounds(a: &App, c: &mut Card) {
    if !sounds::kept(a) { return }
    let l: Vec<(String, String)> = a.p.borrow().mailboxes.iter().map(|m: &state::Mailbox| (m.id.clone(), m.view().to_string())).collect();
    if l.is_empty() { return }
    c.tab(); c.heading(tr!("Suono di ogni casella"));
    for (id, label) in l { let now = sounds::of(a, &id); sounds::picker(c, label, &now, move |a, k| sounds::choose(a, &id, k, |a| notices_changed(a))) }
    c.caption(tr!("Vale su tutti i tuoi dispositivi: computer, telefono e sito."));
}
/// Something about the notifications of this computer: kept, and those on the screen follow.
fn notice(a: &Rc<App>, f: impl FnOnce(&mut crate::store::Settings)) { a.store.change(f); popups::changed(a); notices_tab(a) }
fn how_they_look(a: &Rc<App>, c: &mut Card) {
    let i = a.store.load();
    c.tab(); c.heading(tr!("Aspetto delle notifiche")).caption(tr!("Solo su questo computer. Ne compare sempre una sola per mail."));
    let styles = [popups::SYSTEM, popups::FULL, popups::SIMPLE];
    c.cards(vec![tr!("Del sistema"), tr!("Completa"), tr!("Semplice")], styles.iter().position(|s| *s == i.notice_style).unwrap_or(0), move |a, n| if let Some(s) = styles.get(n) { notice(a, |i| i.notice_style = s.to_string()) });
    c.caption(match i.notice_style.as_str() { popups::FULL => tr!("Titolo, inizio della mail e i tasti Segna come letto, Rispondi ed Elimina."), popups::SIMPLE => tr!("Titolo, inizio della mail e un solo tasto, Vai alla mail."), _ => tr!("Le solite notifiche di Windows o di Linux: come e dove si vedono lo decide il sistema.") });
    let test = |c: &mut Card| { c.icon_button("tasto", "i_bell", tr!("Prova sullo schermo"), popups::try_out); };
    if i.notice_style == popups::SYSTEM { return test(c) }
    let (one, many) = popups::preview(a);
    c.tab(); c.heading(tr!("Anteprima")).caption(tr!("Una mail sola")).notices(one).caption(tr!("Più mail insieme, con una toccata")).notices(many); test(c);
    c.tab(); c.chosen(tr!("Raggruppa per"), vec![(popups::BY_MAILBOX.into(), tr!("Casella")), (popups::BY_SENDER.into(), tr!("Mittente")), (popups::BY_NOTHING.into(), tr!("Nessun gruppo"))], &i.notice_groups, |a, k| notice(a, |i| i.notice_groups = k.into()));
    if i.notice_groups != popups::BY_NOTHING { c.chosen(tr!("Righe per gruppo"), (1..=10).map(|n| (n.to_string(), n.to_string())).collect(), &i.notice_rows.to_string(), |a, k| notice(a, |i| i.notice_rows = k.parse().unwrap_or(4))); c.caption(tr!("Le altre si aprono con un tocco.")); }
    c.tab(); c.heading(tr!("Dove"));
    let names = vec![tr!("In alto a sinistra"), tr!("In alto al centro"), tr!("In alto a destra"), tr!("In basso a sinistra"), tr!("In basso al centro"), tr!("In basso a destra")];
    c.caption(names[i.notice_place.min(5) as usize].clone());
    let tint = a.p.borrow().mailboxes.first().map_or(themes::rgb(themes::TINTS[0].1), |c| themes::from_text(&c.color));
    c.place(names, i.notice_place as usize, tint, |a, n| notice(a, |i| i.notice_place = n as u32));
    c.tab(); c.heading(tr!("Quanto restano"));
    c.yes(tr!("Finché non le chiudi"), "", i.notice_stays, |a, yes| notice(a, |i| i.notice_stays = yes));
    if !i.notice_stays {
        let keep = |a: &Rc<App>| { match seconds(&v("secondi")) { Some(n) => { remove("errore secondi"); remove("secondi"); a.of(&tr!("Salvato: {0} secondi", n)); notice(a, |i| i.notice_seconds = n) } None => { write_down("errore secondi", tr!("Scrivi un numero di secondi da 2 a 3600.")); notices_tab(a) } } };
        c.field_submit("secondi", tr!("Secondi"), "8", &i.notice_seconds.to_string(), keep).error(v("errore secondi")).icon_button("tasto2", "", tr!("Salva"), keep);
        c.caption(tr!("Con il mouse sopra il tempo si ferma."));
    }
    if cfg!(windows) { c.tab(); c.yes(tr!("Aspetta quando c’è qualcosa a schermo intero"), tr!("Durante giochi, film e presentazioni non compaiono: le vedi tutte appena finisci."), i.notice_waits, |a, yes| notice(a, |i| i.notice_waits = yes)); }
}
fn seconds(t: &str) -> Option<u32> { t.trim().parse().ok().filter(|n| (2..=3600).contains(n)) }
fn computer(a: &Rc<App>) {
    let i = a.store.load();
    let mut c = card(a, "computer");
    c.tab(); c.heading(tr!("Apertura"));
    let start = startup::at_start();
    c.chosen(tr!("Quando accendi il PC"), startup::Start::ALL.iter().map(|(s, k)| (k.to_string(), match s { startup::Start::No => tr!("Non si apre"), startup::Start::Hidden => tr!("Accanto all’orologio"), startup::Start::Large => tr!("Finestra ingrandita") })).collect(), start.key(), |a, k| { if let Err(e) = startup::change(startup::Start::from_key(k)) { a.of(&e.to_string()) } tray::update(a); computer(a) });
    c.caption(match start { startup::Start::No => tr!("Finché non la apri tu non avvisa della posta nuova."), startup::Start::Hidden => tr!("Resta un’icona accanto all’orologio, e avvisa della posta nuova."), startup::Start::Large => tr!("Si apre da sola, grande quanto lo schermo.") });
    c.chosen(tr!("Quando la apri tu"), vec![("normale".into(), tr!("Finestra normale")), ("grande".into(), tr!("Finestra ingrandita"))], if i.open_large { "grande" } else { "normale" }, |a, k| { a.store.change(|i| i.open_large = k == "grande"); computer(a) });
    c.tab(); c.chosen(tr!("Disegno della finestra"), vec![(store::CARD.into(), tr!("La scheda grafica")), (store::SOFTWARE.into(), tr!("Il processore"))], if i.renderer == store::SOFTWARE { store::SOFTWARE } else { store::CARD }, |a, k| { a.store.change(|i| i.renderer = k.into()); computer(a) });
    c.caption(tr!("Con il processore Posta usa meno memoria, ma le scritte vengono meno curate. Vale dal prossimo avvio."));
    c.tab();
    if cfg!(windows) { c.yes(tr!("Chiedi Windows Hello per aprire"), tr!("Impronta, volto o PIN all’avvio e dopo cinque minuti senza usarla."), i.lock, |a, yes| { lock::change(a, yes); computer(a) }); }
    c.tab(); c.heading(tr!("Server")).caption(tr!("Per usare un altro server esci e scrivi il suo indirizzo."));
    c.icon_button("rosso", "i_leave", tr!("Esci"), |a| { sheet::close(a); a.f.invoke_footer("esci".into()) });
    show(c, a, "computer");
}
pub fn security(a: &Rc<App>) { let mut c = card(a, "sicurezza"); sic::cards(a, &mut c); show(c, a, "sicurezza") }
pub fn assistants(a: &Rc<App>) { let mut c = card(a, "assistenti"); sic::assistant_cards(a, &mut c); show(c, a, "assistenti") }
pub fn users(a: &Rc<App>) { let mut c = card(a, "utenti"); people::cards(a, &mut c); show(c, a, "utenti") }
/// The version of this app, and where newer ones come from.
fn version(c: &mut Card, a: &App) {
    c.heading(format!("Posta {}", env!("CARGO_PKG_VERSION")));
    c.icon_button("tasto2", "i_refresh", tr!("Cerca aggiornamenti"), |a| { a.of(&tr!("Cerco…")); update::search_now() });
    if c_e("da dove") {
        c.field("repo", tr!("Repo su GitHub"), "", &update::place(&a.store)).secret("gettone", tr!("Token di GitHub"), if a.store.token().is_some() { tr!("Non cambiato") } else { tr!("Solo se la repo è privata") });
        c.caption(tr!("Da qualunque parte arrivino, si installano solo versioni firmate con la chiave di questa app.")).error(v("esito"));
        c.icon_button("tasto", "", tr!("Salva e prova"), |a| {
            let (r, g) = (v("repo").trim().to_string(), v("gettone").trim().to_string());
            let repo = update::repo(&r);
            if !r.is_empty() && repo.is_none() { write_down("esito", tr!("Questa non è una repo di GitHub.")); return sign_ins(a) }
            if !g.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') { write_down("esito", tr!("Questo non sembra un token di GitHub.")); return sign_ins(a) }
            a.store.change(|i| i.repo = repo); if !g.is_empty() { a.store.put_token(Some(g)); remove("gettone") }
            write_down("esito", tr!("Provo…")); sign_ins(a);
            let d = a.store.clone();
            a.run(async move { Ok(update::sample(d).await) }, |a, r| if let Ok(r) = r && sheet::here("impostazioni/accessi") { write_down("esito", r.unwrap_or_else(|e| e)); sign_ins(a) });
        });
    } else { c.icon_button("tasto2", "", tr!("Da dove si aggiorna"), |a| { write_down("da dove", "1"); sign_ins(a) }); }
}
pub fn sign_ins(a: &Rc<App>) {
    let mut c = card(a, "accessi");
    version(&mut c, a);
    if is_manager(a) { c.tab(); sic::sign_in_cards(a, &mut c) }
    show(c, a, "accessi");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn free_seconds() { assert_eq!((seconds(" 25 "), seconds("1"), seconds("4000"), seconds("otto")), (Some(25), None, None, None)) }
    #[test]
    fn rules_and_waits() {
        assert_eq!(descrivi(&json!({"all": true, "conditions": [{"in": "subject", "words": "fattura"}, {"in": "from", "words": "@example.com"}]})), "Oggetto: “fattura” e Mittente: “@example.com”");
        assert!(descrivi(&json!({"all": false, "conditions": [{"in": "any", "words": "a"}, {"in": "any", "words": "b"}]})).contains(" oppure "));
        assert_eq!(rule("from", " x "), json!({"all": true, "conditions": [{"in": "from", "words": "x"}]}));
        assert_eq!((waiting(0), waiting(30), waiting(60), waiting(120)), (tr!("Non aspettare: parte subito"), "30 secondi".into(), "1 minuto".into(), "2 minuti".into()));
    }
}

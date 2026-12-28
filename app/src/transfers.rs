//! Takes the mail of a mailbox away in a file, and puts it back. As on the site (TransferSettings.tsx).
use crate::{api::{Api, Body, Error, Outcome, q}, app::{App, then}, sheet::{self, Card, Entry, c_e, datum, list, n, put, remove, s, v, write_down}};
use serde_json::{Value, json};
use std::{cell::RefCell, path::{Path, PathBuf}, rc::Rc, sync::{Arc, atomic::{AtomicBool, Ordering::Relaxed}}, time::Duration};

const SHORTEST: usize = 8;
/// The settings can be closed meanwhile: it stays here.
#[derive(Clone, Default)]
enum Upload { #[default] Idle, Sending { name: String, sent: u64, size: u64, stop: Arc<AtomicBool> }, /** On the server, waiting for its password. */ Locked { name: String, id: String, account: String, folder: String, wrong: bool }, Failed(String) }
thread_local!(static U: RefCell<Upload> = Default::default());
thread_local!(static ASKING: RefCell<bool> = const { RefCell::new(false) });

fn redraw(a: &Rc<App>) { if sheet::here("impostazioni/lettura") { crate::settings::reading(a) } }
fn set(a: &Rc<App>, u: Upload) { U.set(u); redraw(a) }
/// How it went, or how it is going, in one sentence.
pub fn told(t: &Value) -> String {
    let out = s(t, "kind") == "export";
    let mut l = vec![if out { tr!("Esportati: {0}", n(t, "done")) } else { tr!("Importati: {0}", n(t, "done")) }];
    if !out && n(t, "skipped") > 0 { l.push(tr!("già presenti: {0}", n(t, "skipped"))) }
    if n(t, "failed") > 0 { l.push(tr!("non riusciti: {0}", n(t, "failed"))) }
    let count = l.join(", ");
    match s(t, "state") {
        "failed" => { let e = Some(s(t, "error")).filter(|e| !e.is_empty()).map_or_else(|| tr!("Non riuscito"), Into::into); if n(t, "done") + n(t, "skipped") > 0 { format!("{e} {count}") } else { e } }
        "cancelled" => format!("{} {count}", if out { tr!("Esportazione fermata.") } else { tr!("Importazione fermata.") }),
        "running" => format!("{}% · {count}", n(t, "percent")),
        _ => count,
    }
}
fn running(t: &Value) -> bool { s(t, "state") == "running" }
/// Asks the server how it's going, and again as long as something is running.
pub fn follow(a: &Rc<App>) {
    if ASKING.replace(true) { return }
    let api = a.api.clone();
    a.run(async move { api.load("api/transfers").await }, |a, r| {
        ASKING.set(false);
        if let Ok(l) = r { let go = list(&l).iter().any(running) || c_e("trasferimento atteso"); put("trasferimenti", l); redraw(a); if go && sheet::here("impostazioni/lettura") { later(a) } }
    });
}
fn later(a: &Rc<App>) { a.run(async { tokio::time::sleep(Duration::from_secs(1)).await; Ok(()) }, |a, _| if sheet::here("impostazioni/lettura") { follow(a) }) }
fn outcome(c: &mut Card, t: Option<&Value>, mailboxes: &[(String, String)], now: &str) {
    let Some(t) = t else { return };
    let whose = if mailboxes.len() > 1 && s(t, "accountId") != now { mailboxes.iter().find(|x| x.0 == s(t, "accountId")).map(|x| format!(" ({})", x.1)).unwrap_or_default() } else { String::new() };
    let id = s(t, "id").to_string();
    c.entry(Entry::of(told(t) + &whose).with("i_close", if running(t) { tr!("Ferma") } else { tr!("Chiudi") }, move |a| { let (api, id) = (a.api.clone(), id.clone()); a.run(async move { api.submit("DELETE", &format!("api/transfers/{}", q(&id)), Value::Null).await }, |a, _| follow(a)) }));
}
pub fn draw(a: &Rc<App>, c: &mut Card) {
    let (mailboxes, folders) = {
        let p = a.p.borrow();
        let l: Vec<(String, String)> = p.mailboxes.iter().map(|m| (m.id.clone(), m.view().to_string())).collect();
        let now = if l.iter().any(|x| x.0 == v("casella trasferita")) { v("casella trasferita") } else { l.first().map(|x| x.0.clone()).unwrap_or_default() };
        let f: Vec<(String, String)> = p.mailboxes.iter().filter(|m| m.id == now).flat_map(|m| m.folders.iter()).filter(|f| f.selectable).map(|f| (f.path.clone(), f.label())).collect();
        write_down("casella trasferita", now);
        (l, f)
    };
    if mailboxes.is_empty() { return }
    let now = v("casella trasferita");
    let l = list(&datum("trasferimenti").unwrap_or_default());
    let last = |k: &str| l.iter().find(|t| s(t, "kind") == k);
    let busy = |k: &str| last(k).is_some_and(running);
    let with = |first: String| std::iter::once((String::new(), first)).chain(folders.iter().cloned()).collect::<Vec<_>>();
    c.tab(); c.heading(tr!("Importa ed esporta la posta"));
    if mailboxes.len() > 1 { c.chosen(tr!("Casella da esportare o in cui importare"), mailboxes.clone(), &now, |a, k| { write_down("casella trasferita", k); for k in ["da esportare", "dove importare"] { remove(k) } redraw(a) }); }
    c.chosen(tr!("Cosa esportare"), with(tr!("Tutte le cartelle")), &v("da esportare"), |a, k| { write_down("da esportare", k); redraw(a) });
    let locked = c_e("file protetto");
    c.yes(tr!("Proteggi il file con una password"), "", locked, |a, yes| { if yes { write_down("file protetto", "1") } else { for k in ["file protetto", "password file", "password file 2"] { remove(k) } } redraw(a) });
    if locked { c.secret("password file", tr!("Password del file"), "").secret("password file 2", tr!("Ripeti la password"), ""); }
    if !busy("export") { c.icon_button("tasto2", "i_download", tr!("Esporta"), export); }
    c.error(v("errore esportazione")); outcome(c, last("export"), &mailboxes, &now);
    c.caption(format!("{} {}", tr!("Scarica uno ZIP con un file MBOX per cartella: lo leggono Posta, Thunderbird, Apple Mail e molti altri."),
        if locked { tr!("Senza la password non si apre, e se la perdi nessuno può recuperarla. Fuori da Posta serve un programma come 7-Zip: Windows da solo non ci riesce. I nomi delle cartelle restano leggibili.") } else { tr!("Il file non è cifrato: tienilo in un posto sicuro.") }));
    c.tab(); c.chosen(tr!("Dove importare"), with(tr!("Nelle cartelle indicate dal file")), &v("dove importare"), |a, k| { write_down("dove importare", k); redraw(a) });
    match U.with_borrow(Clone::clone) {
        Upload::Sending { name, sent, size, stop } => { c.entry(Entry::of(tr!("Carico {0}: {1}%. Tieni aperta Posta finché non è caricato.", name, sent * 100 / size.max(1))).with("i_close", tr!("Ferma"), move |_| stop.store(true, Relaxed))); }
        Upload::Locked { name, wrong, .. } => {
            if wrong { c.error(tr!("Password sbagliata. Riprova.")); } else { c.caption(tr!("{0} è protetto: scrivi la password del file.", name)); }
            c.secret("password importata", tr!("Password del file"), "").icon_button("tasto", "", tr!("Importa"), |a| if !v("password importata").is_empty() { start(a, Some(v("password importata"))) });
            c.icon_button("tasto2", "", tr!("Annulla"), |a| { discard(a); set(a, Upload::Idle) });
        }
        u => {
            if !busy("import") { c.icon_button("tasto2", "i_folder", tr!("Importa"), choose); }
            if let Upload::Failed(e) = u { c.error(e); } else { outcome(c, last("import"), &mailboxes, &now) }
        }
    }
    c.caption(tr!("Va bene uno ZIP, un MBOX o un EML, anche da Thunderbird o Google Takeout. Le cartelle che mancano vengono create e i messaggi che ci sono già non si ripetono. Una volta caricato il file, puoi chiudere Posta."));
}

// ---- out ----

fn export(a: &Rc<App>) {
    let (one, two) = (v("password file"), v("password file 2"));
    let wrong = if !c_e("file protetto") { String::new() } else if one.chars().count() < SHORTEST { tr!("Almeno {0} caratteri.", SHORTEST) } else if one != two { tr!("Le due password non coincidono") } else { String::new() };
    if !wrong.is_empty() { write_down("errore esportazione", wrong); return redraw(a) }
    remove("errore esportazione");
    let account = v("casella trasferita");
    let email: String = a.p.borrow().mailboxes.iter().find(|m| m.id == account).map(|m| m.email.clone()).unwrap_or_default();
    let label = crate::file::safe_name(&format!("Posta-{email}-{}.zip", chrono::Local::now().date_naive()));
    a.run(async move { Ok(rfd::AsyncFileDialog::new().set_file_name(label).save_file().await.map(|f| f.path().to_path_buf())) }, move |a, r| {
        let Ok(Some(to)) = r else { return };
        let id = secret_id();
        let u = format!("api/export?id={id}&accountId={}{}{}", q(&account), Some(v("da esportare")).filter(|f| !f.is_empty()).map(|f| format!("&folder={}", q(&f))).unwrap_or_default(), if one.is_empty() { "" } else { "&locked=1" });
        for k in ["file protetto", "password file", "password file 2"] { remove(k) }
        write_down("trasferimento atteso", "1"); redraw(a); later(a);
        let api = a.api.clone();
        a.run(async move {
            // Not in the address: it would stay in the logs.
            if !one.is_empty() { api.submit("POST", "api/export", json!({"id": id, "password": one})).await?; }
            save(&api, &u, &to).await.map(|_| to)
        }, |a, r| {
            remove("trasferimento atteso");
            match r { Ok(f) => { let d = f.parent().map(Path::to_path_buf).unwrap_or_default(); a.notify(&tr!("Salvato: {0}", f.file_name().unwrap_or_default().to_string_lossy()), Some((tr!("Apri la cartella"), Box::new(move |_| crate::file::open(&d))))) } Err(e) => { write_down("errore esportazione", e.explain()); a.mistake(&e) } }
            follow(a);
        });
    });
}
fn secret_id() -> String { let mut b = [0u8; 16]; let _ = ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut b); b.iter().map(|x| format!("{x:02x}")).collect() }
fn fault(e: std::io::Error) -> Error { Error::Server { caption: e.to_string(), status: 0, expired: false, code: false } }
/// A piece at a time: it can be larger than the memory. Half a file is never left with the final name.
async fn save(api: &Api, u: &str, to: &Path) -> Outcome<()> {
    use std::io::Write;
    let half = PathBuf::from(format!("{}.part", to.display()));
    let r = async {
        let mut r = api.open("GET", u, Body::Nothing, 24 * 3600).await?;
        let mut f = std::fs::File::create(&half).map_err(fault)?;
        while let Some(b) = r.chunk().await.map_err(|_| Error::Unreachable)? { f.write_all(&b).map_err(fault)? }
        f.sync_all().map_err(fault)?;
        std::fs::rename(&half, to).map_err(fault)
    }.await;
    if r.is_err() { let _ = std::fs::remove_file(&half); }
    r
}

// ---- in ----

fn choose(a: &Rc<App>) {
    a.run(async { Ok(rfd::AsyncFileDialog::new().add_filter("ZIP, MBOX, EML", &["zip", "mbox", "mbx", "eml"]).add_filter("*", &["*"]).pick_file().await.map(|f| f.path().to_path_buf())) }, |a, r| if let Ok(Some(f)) = r { send(a, f) });
}
fn send(a: &Rc<App>, f: PathBuf) {
    let (account, folder) = (v("casella trasferita"), v("dove importare"));
    let name = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let size = match std::fs::metadata(&f) { Ok(m) => m.len(), Err(e) => return set(a, Upload::Failed(e.to_string())) };
    let stop = Arc::new(AtomicBool::new(false));
    set(a, Upload::Sending { name: name.clone(), sent: 0, size, stop: stop.clone() });
    let (api, n2, mark) = (a.api.clone(), name.clone(), stop.clone());
    a.run(async move {
        let r = api.submit("POST", "api/import", json!({"name": n2, "size": size})).await?;
        let id = s(&r, "id").to_string();
        let r = pieces(&api, &id, &f, size, n(&r, "chunk").max(1) as u64, &mark).await;
        match r { Ok(true) => Ok(Some(id)), r => { let _ = api.submit("DELETE", &format!("api/import/{}", q(&id)), Value::Null).await; r.map(|_| None) } }
    }, move |a, r| match r {
        Ok(Some(id)) => { U.set(Upload::Locked { name, id, account, folder, wrong: false }); start(a, None) }
        Ok(None) => set(a, Upload::Idle),
        Err(e) => set(a, Upload::Failed(lost(&e))),
    });
}
fn lost(e: &Error) -> String { if matches!(e, Error::Slow | Error::Unreachable) { tr!("Caricamento non riuscito: controlla la rete e riprova.") } else { e.explain() } }
/// False: stopped. A lost connection isn't the end: it goes on from what arrived.
async fn pieces(api: &Arc<Api>, id: &str, f: &Path, size: u64, chunk: u64, stop: &AtomicBool) -> Outcome<bool> {
    let (mut at, mut bad) = (0, 0u32);
    while at < size {
        if stop.load(Relaxed) { return Ok(false) }
        let f = f.to_path_buf();
        let b = tokio::task::spawn_blocking(move || crate::uploads::piece(&f, at, chunk.min(size - at))).await.map_err(|_| Error::Unreachable)?.map_err(fault)?;
        let r = match api.open("PUT", &format!("api/import/{}?at={at}", q(id)), Body::Byte(b), 600).await { Ok(r) => r.text().await.map_err(|_| Error::Unreachable).map(|t| serde_json::from_str::<Value>(&t).unwrap_or_default()["received"].as_u64().unwrap_or(at)), Err(e) => Err(e) };
        match r {
            Ok(n) if n > at => { at = n; bad = 0; then(move |a| { U.with_borrow_mut(|u| if let Upload::Sending { sent, .. } = u { *sent = n }); redraw(a) }) }
            // Refused for a reason: trying again wouldn't help.
            Err(e @ (Error::GoneOut | Error::Certificate)) => return Err(e),
            Err(e @ Error::Server { status: 1..500, .. }) => return Err(e),
            r => { bad += 1; if bad > 6 { return Err(r.err().unwrap_or(Error::Unreachable)) } tokio::time::sleep(Duration::from_secs(1 << bad)).await }
        }
    }
    Ok(true)
}
/// Starts the import of an uploaded file. If it needs a password the file stays there, and it is asked for.
fn start(a: &Rc<App>, password: Option<String>) {
    let Upload::Locked { name, id, account, folder, .. } = U.with_borrow(Clone::clone) else { return };
    let (api, i2, tried) = (a.api.clone(), id.clone(), password.is_some());
    let body = json!({"accountId": account, "folder": Some(&folder).filter(|f| !f.is_empty()), "password": password});
    remove("password importata");
    a.run(async move { api.submit("POST", &format!("api/import/{}", q(&i2)), body).await }, move |a, r| match r {
        Ok(_) => { set(a, Upload::Idle); follow(a) }
        Err(Error::Server { status: 423, .. }) => set(a, Upload::Locked { name, id, account, folder, wrong: tried }),
        Err(e) => { discard(a); set(a, Upload::Failed(lost(&e))) }
    });
}
fn discard(a: &Rc<App>) { if let Upload::Locked { id, .. } = U.with_borrow(Clone::clone) { let api = a.api.clone(); a.run(async move { api.submit("DELETE", &format!("api/import/{}", q(&id)), Value::Null).await }, |_, _| {}) } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn in_one_sentence() {
        let t = |x: Value| told(&x);
        assert_eq!(t(json!({"kind": "export", "state": "running", "done": 3, "percent": 12})), "12% · Esportati: 3");
        assert_eq!(t(json!({"kind": "import", "state": "done", "done": 3, "skipped": 2, "failed": 1})), "Importati: 3, già presenti: 2, non riusciti: 1");
        assert_eq!(t(json!({"kind": "import", "state": "failed", "error": "Spazio finito", "done": 0})), "Spazio finito");
        assert_eq!(t(json!({"kind": "export", "state": "cancelled", "done": 4})), "Esportazione fermata. Esportati: 4");
        assert_eq!(secret_id().len(), 32);
    }
}

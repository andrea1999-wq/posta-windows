//! Notifiche del sistema. Toccarne una apre il messaggio.
use tauri::AppHandle;

#[cfg(windows)]
mod sistema {
    use super::*;
    use std::{collections::HashMap, sync::Mutex};
    use windows::{Data::Xml::Dom::XmlDocument, Foundation::TypedEventHandler, UI::Notifications::{ToastNotification, ToastNotificationManager}, Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID, core::{HSTRING, Result}};
    const ID: &str = "it.posta.app";
    const GRUPPO: &str = "posta";
    // Windows chiama chi ha mostrato l'avviso solo finché l'oggetto esiste.
    static VIVE: Mutex<Option<HashMap<String, ToastNotification>>> = Mutex::new(None);

    /// Nome e icona con cui Windows mostra gli avvisi.
    pub fn prepara(icona: &std::path::Path) {
        unsafe { let _ = SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(ID)); }
        if let Ok(k) = windows_registry::CURRENT_USER.create(format!(r"Software\Classes\AppUserModelId\{ID}")) { let _ = k.set_string("DisplayName", "Posta"); let _ = k.set_string("IconUri", icona.to_string_lossy().as_ref()); }
    }
    fn testo(s: &str) -> String { s.chars().filter(|c| !c.is_control() || *c == '\n').map(|c| match c { '&' => "&amp;".into(), '<' => "&lt;".into(), '>' => "&gt;".into(), '"' => "&quot;".into(), c => c.to_string() }).collect() }
    /// L'etichetta di Windows ha un limite di 64 caratteri.
    fn etichetta(t: &str) -> HSTRING { HSTRING::from(if t.is_empty() { "posta".into() } else { t.chars().take(64).collect::<String>() }) }
    pub fn mostra(h: &AppHandle, titolo: &str, corpo: &str, tag: &str, url: &str) {
        let r = (|| -> Result<()> {
            let x = XmlDocument::new()?;
            // La prima riga a sé: Windows ne mostra al massimo quattro e taglia il resto.
            let righe: String = corpo.splitn(2, '\n').map(|r| format!("<text>{}</text>", testo(r))).collect();
            x.LoadXml(&HSTRING::from(format!(r#"<toast><visual><binding template="ToastGeneric"><text>{}</text>{righe}</binding></visual></toast>"#, testo(titolo))))?;
            let t = ToastNotification::CreateToastNotification(&x)?;
            t.SetTag(&etichetta(tag))?;
            t.SetGroup(&HSTRING::from(GRUPPO))?;
            let (h, url) = (h.clone(), url.to_string());
            t.Activated(&TypedEventHandler::new(move |_, _| { crate::apri(&h, Some(&url)); Ok(()) }))?;
            ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(ID))?.Show(&t)?;
            let mut v = VIVE.lock().unwrap();
            let v = v.get_or_insert_default();
            if v.len() > 200 { v.clear() }
            v.insert(tag.into(), t);
            Ok(())
        })();
        if let Err(e) = r { eprintln!("avviso non mostrato: {e}") }
    }
    pub fn togli(tag: &str) {
        if let Some(v) = VIVE.lock().unwrap().as_mut() { v.remove(tag); }
        if let Ok(s) = ToastNotificationManager::History() { let _ = s.RemoveGroupedTagWithId(&etichetta(tag), &HSTRING::from(GRUPPO), &HSTRING::from(ID)); }
    }
}

#[cfg(target_os = "linux")]
mod sistema {
    use super::*;
    use std::{collections::HashMap, sync::{LazyLock, Mutex}};
    static MOSTRATE: LazyLock<Mutex<HashMap<String, u32>>> = LazyLock::new(Default::default);
    pub fn prepara(_: &std::path::Path) {}
    fn testo(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;") }
    pub fn mostra(h: &AppHandle, titolo: &str, corpo: &str, tag: &str, url: &str) {
        let mut n = notify_rust::Notification::new();
        n.appname("Posta").icon("posta").summary(titolo).body(&testo(corpo)).action("default", &tr!("Apri"));
        if let Some(id) = MOSTRATE.lock().unwrap().get(tag) { n.id(*id); }
        let (h, tag, url) = (h.clone(), tag.to_string(), url.to_string());
        std::thread::spawn(move || match n.show() {
            Ok(a) => { MOSTRATE.lock().unwrap().insert(tag, a.id()); a.wait_for_action(|x| if x == "default" { crate::apri(&h, Some(&url)) }) }
            Err(e) => eprintln!("avviso non mostrato: {e}"),
        });
    }
    pub fn togli(tag: &str) {
        let Some(id) = MOSTRATE.lock().unwrap().remove(tag) else { return };
        // Sostituirla con una che scade subito la chiude.
        std::thread::spawn(move || if let Ok(a) = notify_rust::Notification::new().appname("Posta").summary("Posta").id(id).show() { a.close() });
    }
}
pub use sistema::*;

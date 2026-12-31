//! Notifications of the system. Touching one opens the message.
use crate::app::then;
fn tap(url: &str) {
    let u = url.to_string();
    then(move |a| a.open_notice(&u))
}

#[cfg(windows)]
mod system {
    use super::tap;
    use std::{collections::HashMap, sync::Mutex};
    use windows::{
        Data::Xml::Dom::XmlDocument,
        Foundation::TypedEventHandler,
        UI::Notifications::{ToastNotification, ToastNotificationManager},
        Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID,
        core::{HSTRING, Result},
    };
    /// Not the one of the other Posta for the computer: they can both be installed.
    const ID: &str = "it.posta.app";
    const GROUP: &str = "posta";
    // Windows calls whoever showed the notification only as long as the object exists.
    static ALIVE: Mutex<Option<HashMap<String, ToastNotification>>> = Mutex::new(None);

    /// Name and icon Windows shows them with.
    pub fn prepare(glyph: &std::path::Path) {
        unsafe {
            let _ = SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(ID));
        }
        if let Ok(k) = windows_registry::CURRENT_USER.create(format!(r"Software\Classes\AppUserModelId\{ID}")) {
            let _ = k.set_string("DisplayName", "Posta");
            let _ = k.set_string("IconUri", glyph.to_string_lossy().as_ref());
        }
    }
    fn caption(s: &str) -> String {
        s.chars()
            .filter(|c| !c.is_control() || *c == '\n')
            .map(|c| match c {
                '&' => "&amp;".into(),
                '<' => "&lt;".into(),
                '>' => "&gt;".into(),
                '"' => "&quot;".into(),
                c => c.to_string(),
            })
            .collect()
    }
    /// The label has a limit of 64 characters.
    fn tag_label(t: &str) -> HSTRING {
        HSTRING::from(if t.is_empty() { "posta".into() } else { t.chars().take(64).collect::<String>() })
    }
    /// `quiet`: the mailbox has a sound of its own, or none.
    pub fn show(heading: &str, body: &str, tag: &str, url: &str, quiet: bool) {
        let r = (|| -> Result<()> {
            let x = XmlDocument::new()?;
            // The first line on its own: Windows shows four at most and cuts the rest.
            let rows: String = body.splitn(2, '\n').map(|r| format!("<text>{}</text>", caption(r))).collect();
            x.LoadXml(&HSTRING::from(format!(
                r#"<toast><visual><binding template="ToastGeneric"><text>{}</text>{rows}</binding></visual>{}</toast>"#,
                caption(heading),
                if quiet { r#"<audio silent="true"/>"# } else { "" }
            )))?;
            let t = ToastNotification::CreateToastNotification(&x)?;
            t.SetTag(&tag_label(tag))?;
            t.SetGroup(&HSTRING::from(GROUP))?;
            let url = url.to_string();
            t.Activated(&TypedEventHandler::new(move |_, _| {
                tap(&url);
                Ok(())
            }))?;
            ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(ID))?.Show(&t)?;
            let mut v = ALIVE.lock().unwrap();
            let v = v.get_or_insert_default();
            if v.len() > 200 {
                v.clear()
            }
            v.insert(tag.into(), t);
            Ok(())
        })();
        if let Err(e) = r {
            eprintln!("avviso non mostrato: {e}")
        }
    }
    pub fn remove(tag: &str) {
        if let Some(v) = ALIVE.lock().unwrap().as_mut() {
            v.remove(tag);
        }
        if let Ok(s) = ToastNotificationManager::History() {
            let _ = s.RemoveGroupedTagWithId(&tag_label(tag), &HSTRING::from(GROUP), &HSTRING::from(ID));
        }
    }
}

#[cfg(target_os = "linux")]
mod system {
    use super::tap;
    use std::{
        collections::HashMap,
        sync::{LazyLock, Mutex},
    };
    static SHOWN: LazyLock<Mutex<HashMap<String, u32>>> = LazyLock::new(Default::default);
    pub fn prepare(_: &std::path::Path) {}
    fn caption(s: &str) -> String {
        s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
    }
    pub fn show(heading: &str, body: &str, tag: &str, url: &str, quiet: bool) {
        let mut n = notify_rust::Notification::new();
        n.appname("Posta").icon("posta").summary(heading).body(&caption(body)).action("default", &tr!("Apri"));
        if quiet {
            n.hint(notify_rust::Hint::SuppressSound(true));
        }
        if let Some(id) = SHOWN.lock().unwrap().get(tag) {
            n.id(*id);
        }
        let (tag, url) = (tag.to_string(), url.to_string());
        std::thread::spawn(move || match n.show() {
            Ok(a) => {
                SHOWN.lock().unwrap().insert(tag, a.id());
                a.wait_for_action(|x| {
                    if x == "default" {
                        tap(&url)
                    }
                })
            }
            Err(e) => eprintln!("avviso non mostrato: {e}"),
        });
    }
    pub fn remove(tag: &str) {
        let Some(id) = SHOWN.lock().unwrap().remove(tag) else { return };
        // Replaced by one that ends at once, it closes.
        std::thread::spawn(move || {
            if let Ok(a) = notify_rust::Notification::new().appname("Posta").summary("Posta").id(id).show() {
                a.close()
            }
        });
    }
}
pub use system::*;

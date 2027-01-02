//! The start: the server, signing in and out.
use super::*;

impl App {
    pub fn begin(self: &Rc<Self>) {
        let i = self.store.load();
        if i.url().is_none() {
            crate::way_settings::show_first(self);
            self.f.set_screen("collega".into());
            return;
        }
        if self.store.sign_in().is_none() {
            self.f.set_screen("accesso".into());
            return;
        }
        self.f.set_screen("posta".into());
        self.f.invoke_focus_list();
        self.from_disk();
        self.io();
        self.load(true, false);
    }
    /// As it was last time, while the server answers.
    pub(super) fn from_disk(self: &Rc<Self>) {
        let l = |k: &str| self.stash.load(k, 30 * stash::DAY).and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        if let Some(v) = l("io") {
            self.p.borrow_mut().io = v;
            self.follow()
        }
        if let Some(v) = l("caselle") {
            self.put_mailboxes(&v)
        }
        if let Some(v) = l("cartelle") {
            self.put_folders(&v)
        }
    }
    pub(super) fn gone_out(self: &Rc<Self>) {
        if self.f.get_screen() != "posta" {
            return;
        }
        self.empty_out();
        self.f.set_screen("accesso".into());
    }
    pub fn empty_out(self: &Rc<Self>) {
        crate::composer::let_go(self);
        crate::signatures::empty_out();
        crate::more::close(self);
        RESUMED.set(false);
        self.stash.empty_out();
        self.kept.empty_out();
        self.f.set_away("".into());
        *self.p.borrow_mut() = Mail::default();
        self.close_reading();
        self.photo.borrow_mut().clear();
        self.photo_bytes.borrow_mut().clear();
        self.model.set_vec(vec![]);
        self.folders_shown.set_vec(vec![]);
    }
    pub(super) fn io(self: &Rc<Self>) {
        let api = self.api.clone();
        let s = self.stash.clone();
        self.run(
            async move {
                let g = s.round();
                let v = api.load("api/me").await?;
                s.write_down("io", v.to_string().as_bytes(), g);
                Ok(v)
            },
            |a, r| match r {
                Ok(v) => {
                    a.f.set_user_name(v["name"].as_str().unwrap_or("").into());
                    a.p.borrow_mut().io = v;
                    a.follow();
                    a.folders();
                    crate::signatures::ahead(a)
                }
                Err(e) => a.mistake(&e),
            },
        );
    }
    /// Everything may have changed: the settings came in from a file.
    pub fn renew_all(self: &Rc<Self>) {
        self.io();
        self.refresh()
    }
    pub(super) fn test_server(self: &Rc<Self>, t: &str, key: Option<String>) {
        let u = match net::server_url(t) {
            Ok(u) => u,
            Err(e) => return self.f.set_error(e.into()),
        };
        let way = match crate::way_settings::read_first(self) {
            Ok(w) => w,
            Err(e) => return self.f.set_error(e.into()),
        };
        self.f.set_error("".into());
        self.f.set_waiting(true);
        self.rt.spawn(async move {
            let r = net::try_out(&u, key.as_deref(), &way).await;
            then(move |a| {
                a.f.set_waiting(false);
                match r {
                    Ok(None) => {
                        a.store.put_way(way);
                        a.store.change(|i| {
                            i.addr = u.to_string();
                            i.key = key;
                            i.latest = 0
                        });
                        a.f.set_addr("".into());
                        a.f.set_screen("accesso".into())
                    }
                    Ok(Some(c)) => {
                        *a.certificate.borrow_mut() = Some((c.key, u.to_string()));
                        a.f.set_fingerprint(c.fingerprint.into())
                    }
                    Err(e) => a.f.set_error(e.into()),
                }
            })
        });
    }
    pub(super) fn enter(self: &Rc<Self>, u: &str, p: &str, k: &str) {
        self.f.set_error("".into());
        self.f.set_waiting(true);
        let (api, v) = (self.api.clone(), json!({"username": u.trim(), "password": p, "code": k.trim()}));
        self.rt.spawn(async move {
            let r = api.submit("POST", "auth/password/login", v).await;
            then(move |a| {
                a.f.set_waiting(false);
                match r {
                    Ok(_) if a.store.sign_in().is_some() => {
                        a.f.set_code(false);
                        a.begin();
                        crate::notices::wake()
                    }
                    Ok(_) => a.f.set_error(Error::GoneOut.explain().into()),
                    Err(Error::Server { code: true, caption, .. }) => {
                        if a.f.get_code() {
                            a.f.set_error(caption.into())
                        }
                        a.f.set_code(true)
                    }
                    Err(e) => a.f.set_error(e.explain().into()),
                }
            })
        });
    }
}

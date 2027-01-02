//! The window's buttons and keys tied to what they do, and the preferences.
use super::*;

impl App {
    pub(super) fn icon_button(self: &Rc<Self>, t: &str, ctrl: bool) -> bool {
        use slint::platform::Key;
        let e = |k: Key| t == SharedString::from(k).as_str();
        // Over everything else: underneath are keys that delete or archive.
        if crate::pdf::is_open() {
            if e(Key::Escape) {
                crate::pdf::close()
            }
            return true;
        }
        if e(Key::Escape)
            && self.invoice.borrow().is_some()
            && !self.f.get_sheet_open()
            && !self.f.get_composing()
            && !self.f.get_menu_is_open()
        {
            self.close_invoice();
            return true;
        }
        if self.f.get_sheet_open() {
            if e(Key::Escape) {
                crate::sheet::back(self);
                return true;
            }
            return false;
        }
        if self.f.get_composing() {
            if e(Key::Escape) {
                crate::composer::close(self);
                return true;
            }
            return false;
        }
        let rows = self.rows.borrow().len() as i32;
        let here = self
            .opened
            .borrow()
            .as_ref()
            .and_then(|a| self.rows.borrow().iter().position(|r| r.has(&a.lead.mail_ref)))
            .map(|n| n as i32);
        let step = |d: i32| {
            if rows > 0 {
                let n = here.map_or(0, |q| (q + d).clamp(0, rows - 1));
                if Some(n) != here
                    && let Some(r) = self.row_at(n)
                {
                    self.open_row(r, true);
                    self.scroll_to(n)
                }
            }
        };
        let opened = self.opened.borrow().clone();
        let up = |id: &str| {
            if let Some(r) = opened.clone() {
                self.command(id, vec![r], self.f.get_mail_x() + 180.0, 60.0)
            }
        };
        // No keys of one letter (j, k, r, e, #, /…): the user never asked for them, and they act without meaning to.
        if e(Key::DownArrow) {
            step(1)
        } else if e(Key::UpArrow) {
            step(-1)
        } else if e(Key::Escape) {
            if self.f.get_menu_is_open() {
                self.f.set_menu_is_open(false)
            } else if !self.marked.borrow().is_empty() {
                self.marked.borrow_mut().clear();
                self.draw()
            } else if !self.f.get_search().is_empty() {
                self.close_search()
            } else {
                self.close_reading();
                self.draw()
            }
        } else if e(Key::Delete) {
            if self.marked.borrow().is_empty() { up("elimina") } else { self.delete(self.choices()) }
        } else if e(Key::F5) || ctrl && t == "r" {
            self.load(false, true);
            self.folders()
        } else if ctrl && (t == "f" || t == "k") {
            self.f.invoke_focus_search();
            self.searching(&self.f.get_search())
        } else if ctrl && t == "n" {
            crate::composer::new_message(self)
        } else if ctrl && t == "p" {
            self.page.print_out()
        } else if ctrl && t == "a" {
            let l = self.rows.borrow().iter().map(|r| r.lead.mail_ref.clone()).collect();
            *self.marked.borrow_mut() = l;
            self.draw()
        } else {
            return false;
        }
        true
    }
    pub(super) fn mark(self: &Rc<Self>, r: Row) {
        {
            let mut s = self.marked.borrow_mut();
            if !s.remove(&r.lead.mail_ref) {
                s.insert(r.lead.mail_ref);
            }
        }
        self.draw()
    }
    pub(super) fn row_at(&self, n: i32) -> Option<Row> {
        self.rows.borrow().get(n as usize).cloned()
    }
    pub(super) fn scroll_to(&self, n: i32) {
        let g = self.groups.borrow();
        let (tall, head) = (self.f.get_row_tall(), 38.0);
        let begins = g.iter().any(|x| x.0 == n as usize);
        self.f.invoke_bring_a(
            n as f32 * tall + head * g.iter().filter(|x| x.0 < n as usize).count() as f32,
            tall + if begins { head } else { 0.0 },
        );
    }
    pub(super) fn close_search(self: &Rc<Self>) {
        self.f.set_search_open(false);
        self.f.set_search("".into());
        self.f.invoke_focus_list();
        if !self.p.borrow().place.search.is_empty() {
            let d = Where { search: String::new(), ..self.p.borrow().place.clone() };
            self.go(d)
        }
    }
    pub(super) fn wire(self: &Rc<Self>) {
        // A cycle would keep everything alive forever: callbacks look the app up instead of holding it.
        let f = &self.f;
        f.on_pc_changed(|| with(|a| a.colors()));
        f.on_link_up(|t| with(|a| a.test_server(&t, None)));
        f.on_confirm_certificate(|| {
            with(|a| {
                let c = a.certificate.borrow_mut().take();
                if let Some((k, u)) = c {
                    a.f.set_fingerprint("".into());
                    a.test_server(&u, Some(k))
                }
            })
        });
        f.on_change_server(|| {
            with(|a| {
                a.certificate.borrow_mut().take();
                a.f.set_fingerprint("".into());
                a.f.set_error("".into());
                a.f.set_addr("".into());
                crate::way_settings::show_first(a);
                a.f.set_screen("collega".into())
            })
        });
        f.on_way_file(|| with(crate::way_settings::choose_first));
        f.on_enter(|u, p, k| with(|a| a.enter(&u, &p, &k)));
        f.on_unlock(|| with(|a| crate::lock::unlock(a)));
        f.on_columns(|| with(|a| a.hide_list(!a.f.get_list_hidden())));
        f.on_room_changed(|| with(|a| a.renew_header(true)));
        f.on_widths(|| {
            with(|a| {
                let (m, e) = (a.f.get_menu_width(), a.f.get_list_width());
                a.store.change(|i| {
                    i.menu_width = m;
                    i.list_width = e
                })
            })
        });
        f.on_go(|v| {
            with(|a| {
                if crate::composer::is_open() {
                    crate::composer::go_away(a)
                }
                a.entry_menu(v)
            })
        });
        f.on_folder_context(|v, x, y| with(|a| a.folder_menu(v, x, y)));
        f.on_tint_chosen(|n| with(|a| a.choose_tint(n as usize, |_| {})));
        f.on_footer(|q| with(|a| a.menu_command(&q)));
        f.on_open(|n, plus| {
            with(|a| {
                if let Some(r) = a.row(n) {
                    if plus || !a.marked.borrow().is_empty() {
                        return a.mark(r);
                    }
                    if !a.p.borrow().place.search.is_empty() {
                        let t = a.p.borrow().place.search.clone();
                        a.remember(&t)
                    }
                    a.open_row(r, true)
                }
            })
        });
        f.on_mark(|n| {
            with(|a| {
                if let Some(r) = a.row(n) {
                    a.mark(r)
                }
            })
        });
        f.on_group_action(|id, q| {
            with(|a| {
                let l = a.group_rows(&id);
                if q == "letto" { a.mark_read(&l, true) } else { a.archive(&l) }
            })
        });
        f.on_row_context(|n, x, y| {
            with(|a| {
                if let Some(r) = a.row(n) {
                    a.row_menu(r, x, y)
                }
            })
        });
        f.on_more_rows(|| with(|a| a.load_more()));
        f.on_reload(|| {
            with(|a| {
                a.load(false, true);
                a.folders()
            })
        });
        f.on_only_unread(|| {
            with(|a| {
                let d = a.p.borrow().place.clone();
                a.go(Where { unread_only: !d.unread_only, ..d })
            })
        });
        f.on_mark_all_read(|| {
            with(|a| {
                let d = a.p.borrow().place.clone();
                a.ask(&tr!("Segna tutto come letto"), &a.f.get_heading(), &tr!("Segna letto"), false, move |a| {
                    a.mark_all_read(d)
                })
            })
        });
        f.on_write_down(|| with(crate::composer::new_message));
        f.on_group(|q| {
            with(|a| {
                if q == "niente" {
                    a.marked.borrow_mut().clear();
                    a.draw()
                } else {
                    let l = a.choices();
                    a.command(&q, l, a.f.get_menu_w() + 180.0, 108.0)
                }
            })
        });
        f.on_searching(|t| with(|a| a.searching(&t)));
        f.on_search_now(|t| with(|a| a.search(&t, true)));
        f.on_suggested(|s| with(|a| a.suggested(s)));
        f.on_remove_recent(|t| {
            with(|a| {
                a.p.borrow_mut().lookups.retain(|x| *x != t.as_str());
                a.searching(&a.f.get_search());
                a.submit("POST", "api/searches/remove".into(), json!({"q": t.as_str()}), |a, v| a.put_lookups(&v))
            })
        });
        f.on_filter(|id| with(|a| a.filter(&id)));
        f.on_close_search(|| with(|a| a.close_search()));
        f.on_swap_dates(|| {
            with(|a| {
                let t = filters::dates_swapped(&a.p.borrow().place.search, language::current());
                a.search(&t, false)
            })
        });
        f.on_show(|n| with(|a| a.show(n, None)));
        f.on_command(|id, x, y| with(|a| a.open_command(&id, x, y)));
        f.on_chosen(|id| {
            with(|a| {
                let s = a.menu.borrow_mut().take();
                if let Some(s) = s {
                    s(a, &id)
                }
            })
        });
        f.on_answer(|yes| {
            with(|a| {
                let d = a.question.borrow_mut().take();
                if yes && let Some(d) = d {
                    d(a)
                }
            })
        });
        f.on_notice_also(|| {
            with(|a| {
                a.f.set_notice_open(false);
                let v = a.notice_also.borrow_mut().take();
                if let Some(v) = v {
                    v(a)
                }
            })
        });
        f.on_notice_tap(|| {
            with(|a| {
                a.f.set_notice_open(false);
                let v = a.notice.borrow_mut().take();
                if let Some(v) = v {
                    v(a)
                }
            })
        });
        f.on_sheet_action(|id, q, x, y| with(|a| crate::sheet::tap(a, &id, &q, (x, y))));
        f.on_sheet_typed(|k, t| crate::sheet::set_typed(&k, t.as_str()));
        f.on_sheet_close(|| with(crate::sheet::back));
        f.on_s_action(|q, x, y| with(|a| crate::composer::tap(a, &q, x, y)));
        f.on_s_typed(|q, t| with(|a| crate::composer::written(a, &q, &t)));
        f.on_s_contact(|t| with(|a| crate::composer::contact(a, &t)));
        f.on_s_remove(|n| with(|a| crate::composer::remove(a, n as usize)));
        f.on_icon_button(|t, c| {
            let mut r = false;
            with(|a| r = a.icon_button(&t, c));
            r
        });
    }
    pub(super) fn entry_menu(self: &Rc<Self>, v: FolderEntry) {
        match v.variant.as_str() {
            "titolo" => {
                let id = v.id.to_string();
                let yes = !v.opened;
                self.shut.borrow_mut().insert(id, yes);
                self.draw_folders()
            }
            "posta" => {
                crate::more::close(self);
                self.f.set_search("".into());
                self.f.set_search_open(false);
                self.close_reading();
                self.go(Where::of((!v.id.is_empty()).then_some(&v.id), &v.mail_folder))
            }
            t => crate::more::open(self, t),
        }
    }
    pub(super) fn menu_command(self: &Rc<Self>, q: &str) {
        match q {
            "esci" => self.ask(&tr!("Esci"), &tr!("Uscire da Posta su questo computer?"), &tr!("Esci"), true, |a| {
                a.ask(
                    &tr!("Confermi di nuovo?"),
                    &tr!("Su questo dispositivo non arriveranno più avvisi finché non rientri."),
                    &tr!("Sì, esci"),
                    true,
                    App::sign_out,
                )
            }),
            q => crate::more::open(self, q),
        }
    }
    fn sign_out(self: &Rc<Self>) {
        let api = self.api.clone();
        self.rt.spawn(async move {
            let _ = api.open("POST", "auth/logout", Body::Nothing, 10).await;
            then(|a| {
                a.store.set_sign_in(None);
                a.gone_out()
            })
        });
    }
    /// The server wants them all together, and gives them back as they are now. Only the walk through the screens sets one without waiting.
    #[cfg(debug_assertions)]
    pub fn preference(self: &Rc<Self>, k: &str, v: Value) {
        self.set_preference(k, v, |_| {})
    }
    pub fn set_preference(self: &Rc<Self>, k: &str, v: Value, then: impl FnOnce(&Rc<App>) + Send + 'static) {
        let mut preferences = self.p.borrow().io["preferences"].clone();
        if !preferences.is_object() {
            return;
        }
        preferences[k] = v;
        let after = preferences.clone();
        self.submit("PUT", "api/preferences".into(), preferences, move |a, r| {
            a.p.borrow_mut().io["preferences"] = if r["theme"].is_string() { r } else { after };
            a.follow();
            then(a)
        });
    }
}

//! Searching: filters, suggestions, latest searches.
use super::*;

impl App {
    pub(super) fn searching(self: &Rc<Self>, t: &str) {
        self.draw_filters(t);
        if let Some(l) = self.own_mailboxes().zip(filters::choosing(t)).map(|(l, x)| {
            l.into_iter()
                .filter(|c| [&c.name, &c.email].iter().any(|n| filters::fold(n).contains(&filters::fold(&x))))
                .collect::<Vec<_>>()
        }) {
            self.lookup.set(self.lookup.get() + 1);
            self.search_timer.stop();
            return self.f.set_suggestions(model(
                l.iter()
                    .map(|c| Suggestion {
                        variant: "casella".into(),
                        caption: caption(c.view()),
                        hint: if c.view() == c.email { "".into() } else { caption(&c.email) },
                        initials: themes::initials(c.view()).into(),
                        tint: themes::from_text(&c.color),
                        ..Default::default()
                    })
                    .collect(),
            ));
        }
        let (written, _) = filters::typing(t);
        let count = if written.is_empty() { 50 } else { 5 };
        let recents: Vec<Suggestion> = filters::recents(&self.p.borrow().lookups, t, count)
            .iter()
            .map(|x| Suggestion { variant: "recente".into(), caption: x.into(), ..Default::default() })
            .collect();
        // The contacts found before stay until the new ones arrive: nothing flickers.
        let before: Vec<Suggestion> = if written.is_empty() {
            vec![]
        } else {
            self.f.get_suggestions().iter().filter(|s| s.variant == "contatto").collect()
        };
        self.f.set_suggestions(model(recents.iter().cloned().chain(before).collect()));
        let round = self.lookup.get() + 1;
        self.lookup.set(round);
        if written.is_empty() {
            return self.search_timer.stop();
        }
        self.search_timer.start(TimerMode::SingleShot, Duration::from_millis(140), move || {
            with(|a| {
                let (api, s) = (a.api.clone(), written.clone());
                a.run(async move { api.load(&format!("api/recipients?q={}", escape(&s))).await }, move |a, r| {
                    let Ok(v) = r else { return };
                    if a.lookup.get() != round || !a.f.get_search_open() {
                        return;
                    }
                    let l: Vec<Person> = serde_json::from_value(v).unwrap_or_default();
                    let mut photo = vec![];
                    let mut all: Vec<Suggestion> =
                        a.f.get_suggestions().iter().filter(|s| s.variant == "recente").collect();
                    all.extend(l.iter().take(6).map(|p| Suggestion {
                        variant: "contatto".into(),
                        caption: caption(p.view()),
                        hint: if p.name.is_empty() { "".into() } else { caption(&p.address) },
                        initials: themes::initials(p.view()).into(),
                        tint: themes::tint_of(&p.address),
                        photo: a.photo_of(p, &mut photo).unwrap_or_default(),
                    }));
                    a.f.set_suggestions(model(all));
                    for (e, v) in photo {
                        a.ask_photos(e, v)
                    }
                });
            })
        });
    }
    /// Those one can choose from: none when looking at a single one, or with a server that doesn't know this filter.
    pub(super) fn own_mailboxes(&self) -> Option<Vec<state::Mailbox>> {
        let p = self.p.borrow();
        (p.mailboxes.len() > 1
            && p.place.mailbox.is_none()
            && state::has(p.io["version"].as_str().unwrap_or(""), (1, 18), (0, 40)))
        .then(|| p.mailboxes.clone())
    }
    pub(super) fn draw_filters(&self, t: &str) {
        let v = |f: Filter, id: &str, i: &str, n: String| {
            let x = f.value(t);
            PopupEntry {
                tick: x.is_some(),
                hint: if matches!(f, Filter::Attachments | Filter::UnreadOnly | Filter::Star) {
                    "".into()
                } else {
                    x.unwrap_or_default().into()
                },
                ..entry(id, i, n)
            }
        };
        let own = self.own_mailboxes().map(|l| {
            let mut e = v(Filter::Mailbox, "8", "i_mailboxes", tr!("Casella"));
            if let Some(c) = l.iter().find(|c| c.email.eq_ignore_ascii_case(&e.hint)) {
                e.hint = c.view().into()
            }
            e
        });
        self.f.set_filters(model(
            own.into_iter()
                .chain(vec![
                    v(Filter::From, "0", "i_user", tr!("Da")),
                    v(Filter::A, "1", "i_send", tr!("A")),
                    v(Filter::Subject, "2", "i_text", tr!("Oggetto")),
                    v(Filter::Attachments, "3", "i_attachment", tr!("Allegati")),
                    v(Filter::UnreadOnly, "4", "i_unread", tr!("Da leggere")),
                    v(Filter::Star, "5", "i_star", tr!("Contrassegnate")),
                    v(Filter::After, "6", "i_calendar", tr!("Dopo il")),
                    v(Filter::Before, "7", "i_calendar", tr!("Prima del")),
                ])
                .collect(),
        ));
    }
    pub(super) fn filter(self: &Rc<Self>, id: &str) {
        let Some(f) = id.parse::<usize>().ok().and_then(|n| filters::ALL.get(n)) else { return };
        let t = self.f.get_search();
        let newer = if f.value(&t).is_some() { f.without(&t) } else { f.with(&t, language::current(), "") };
        let ready = f.value(&newer).is_some() || f.value(&t).is_some();
        self.f.set_search(newer.as_str().into());
        // To be completed: the suggestions show who or which mailbox.
        if !ready {
            self.f.set_search_open(true)
        }
        self.searching(&newer);
        if ready && !self.f.get_search_open() {
            self.search(&newer, false)
        }
    }
    pub(super) fn suggested(self: &Rc<Self>, s: Suggestion) {
        if s.variant == "recente" {
            return self.search(&s.caption, true);
        }
        let addr = if s.hint.is_empty() { &s.caption } else { &s.hint };
        if s.variant == "casella" {
            let t = filters::with_mailbox(&self.f.get_search(), addr);
            self.f.set_search(t.as_str().into());
            self.searching(&t);
            return self.f.invoke_continue_search();
        }
        let t = filters::with_person(&self.f.get_search(), addr);
        self.search(&t, true);
    }
    pub(super) fn search(self: &Rc<Self>, t: &str, remember: bool) {
        let t = t.trim();
        self.f.set_search_open(false);
        self.f.set_search(t.into());
        self.draw_filters(t);
        self.f.invoke_focus_list();
        let d = Where { search: t.into(), ..self.p.borrow().place.clone() };
        if remember {
            self.remember(t)
        }
        if d != self.p.borrow().place {
            self.go(d)
        }
    }
    pub(super) fn remember(self: &Rc<Self>, t: &str) {
        if t.is_empty() {
            return;
        }
        {
            let mut p = self.p.borrow_mut();
            p.lookups.retain(|x| !x.eq_ignore_ascii_case(t));
            p.lookups.insert(0, t.into());
            p.lookups.truncate(50)
        }
        let (api, v) = (self.api.clone(), json!({"q": t}));
        self.run(async move { api.submit("POST", "api/searches", v).await }, |a, r| {
            if let Ok(v) = r {
                a.put_lookups(&v)
            }
        });
    }
    pub(super) fn put_lookups(&self, v: &Value) {
        if let Ok(l) = serde_json::from_value(v.clone()) {
            self.p.borrow_mut().lookups = l
        }
    }
}

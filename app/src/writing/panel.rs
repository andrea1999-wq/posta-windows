//! A menu or a question over the text being written. It's drawn inside the page of the text (`posta.openPanel` in `editor.js`):
//! the web view covers our window, so anything of ours above it would need the message to vanish.
use crate::{
    document::caption as esc,
    header::{css, glyph},
};
use slint::Color;

#[derive(Clone, Default)]
pub struct Choice {
    pub id: String,
    pub glyph: &'static str,
    pub label: String,
    pub hint: String,
    /** "", "first" or "red". */
    pub look: &'static str,
    pub tick: bool,
    /** The font it's written with, to show it. */
    pub font: &'static str,
}
#[derive(Clone, Default)]
pub struct Field {
    pub id: &'static str,
    pub label: String,
    pub value: String,
    /** The kind of `<input>`. */
    pub kind: &'static str,
}
#[derive(Clone, Default)]
pub struct Panel {
    /** The page fills it (`signature_panels.js`). */
    pub inside: bool,
    /** A menu, standing on the buttons below the text. Otherwise a question in the middle. */
    pub menu: bool,
    /** A menu that hangs from the bar above the text. */
    pub top: bool,
    /** Colours to choose from, `#rrggbb`. */
    pub swatches: Vec<&'static str>,
    pub heading: String,
    pub caption: String,
    /** What someone else wrote, to be read before using it. */
    pub text: String,
    pub mistake: String,
    pub fields: Vec<Field>,
    pub choices: Vec<Choice>,
    pub note: String,
}
pub fn choice(id: &str, glyph: &'static str, label: String) -> Choice {
    Choice { id: id.into(), glyph, label, ..Default::default() }
}
impl Choice {
    pub fn hint(self, hint: String) -> Self {
        Self { hint, ..self }
    }
    pub fn look(self, look: &'static str) -> Self {
        Self { look, ..self }
    }
}

fn some_html(h: &str) -> String {
    if h.is_empty() { String::new() } else { format!("<div class=\"c\">{h}</div>") }
}
impl Panel {
    /// bottom, caption, muted, border, accent, full, danger, veil: the same as the header.
    pub fn html(&self, tints: [Color; 8]) -> String {
        let [background, text, muted, border, accent, full, danger, veil] = tints.map(css);
        // The calendar of a date is drawn by the system: it has to know whether it is in the dark.
        let scheme = if tints[0].red() < 128 { "dark" } else { "light" };
        let some = |t: &str, tag: &str, class: &str| {
            if t.is_empty() { String::new() } else { format!("<{tag} class=\"{class}\">{}</{tag}>", esc(t)) }
        };
        let fields: String = self
            .fields
            .iter()
            .map(|f| {
                format!(
                    "<label>{}<input name=\"{}\" type=\"{}\" value=\"{}\" spellcheck=\"false\"></label>",
                    esc(&f.label),
                    f.id,
                    f.kind,
                    esc(&f.value)
                )
            })
            .collect();
        let choices: String = self
            .choices
            .iter()
            .map(|c| {
                format!(
                    "<button type=\"button\" class=\"{} {}\" data-id=\"{}\">{}<span style=\"font-family:{}\">{}{}</span>{}</button>",
                    if self.menu { "e" } else { "b" },
                    c.look,
                    esc(&c.id),
                    glyph(c.glyph),
                    if c.font.is_empty() { "inherit" } else { c.font },
                    esc(&c.label),
                    some(&c.hint, "small", ""),
                    if c.tick { glyph("i_done") } else { String::new() }
                )
            })
            .collect();
        let swatches: String = self
            .swatches
            .iter()
            .map(|c| {
                format!("<button type=\"button\" data-id=\"{c}\" aria-label=\"{c}\" style=\"background:{c}\"></button>")
            })
            .collect();
        let swatches = some_html(&swatches);
        format!(
            "<style>*{{box-sizing:border-box}}.z{{position:absolute;inset:0;color-scheme:{scheme};font:14px/1.4 'Segoe UI Variable Text',system-ui,'Segoe UI',Roboto,sans-serif;color:{text};cursor:default;user-select:none;-webkit-user-select:none}}\
.z.q{{display:grid;place-items:center;padding:16px;background:rgba(10,12,20,.42)}}.x,.m{{overflow:auto;background:{background};border:1px solid {border}}}\
.m.top{{bottom:auto;top:4px}}.c{{display:flex;flex-wrap:wrap;gap:8px;padding:6px 12px 10px}}.c button{{width:30px;height:30px;border-radius:50%;border:1px solid {border}}}.c button:hover,.c button:focus-visible{{outline:2px solid {accent};outline-offset:2px}}.m label{{padding:6px 12px 0}}.m .first{{color:{accent};font-weight:600}}input[type=color]{{padding:5px}}\
.m{{position:absolute;bottom:8px;width:300px;max-height:calc(100% - 16px);border-radius:18px;padding:6px;box-shadow:0 10px 32px rgba(0,0,0,.26);animation:up .15s}}@keyframes up{{from{{opacity:0;transform:translateY(8px)}}}}\
.x{{width:min(400px,100%);max-height:100%;border-radius:24px;padding:22px;box-shadow:0 16px 48px rgba(0,0,0,.34);animation:up .17s}}\
h2{{margin:0 0 6px;font-size:18px;line-height:1.3}}.m h2{{font-size:13.5px;padding:8px 12px 4px;margin:0}}p{{margin:0 0 14px;color:{muted}}}.m p{{font-size:12.5px;padding:6px 12px 8px;margin:0}}p.no{{color:{danger}}}\
button{{all:unset;box-sizing:border-box;display:flex;align-items:center;gap:12px;width:100%;cursor:pointer}}svg{{width:18px;height:18px;flex:none}}button span{{flex:1;min-width:0;overflow-wrap:anywhere}}small{{display:block;font-size:12.5px;font-weight:400;color:{muted}}}\
.e{{padding:8px 12px;border-radius:12px}}.e:hover,button.e:focus-visible{{background:{veil};outline:0}}.b{{justify-content:center;height:42px;border-radius:21px;margin-top:8px;font-weight:600;background:{veil}}}.b span{{flex:0 1 auto}}.b:hover{{filter:brightness(.95)}}\
.b.first{{background:{full};color:#fff}}.red{{color:{danger}}}.b:focus-visible,input:focus{{outline:2px solid {accent};outline-offset:1px}}\
.l{{display:flex;gap:10px}}label{{display:block;flex:1;min-width:0;font-size:13px;color:{muted};margin:0 0 10px}}input{{display:block;width:100%;height:42px;margin-top:4px;border:0;border-radius:14px;padding:0 14px;font:14.5px 'Segoe UI Variable Text',system-ui,'Segoe UI',Roboto,sans-serif;line-height:42px;color:{text};background:{veil}}}\
.wide{{width:min(720px,100%)}}h3{{font-size:13px;margin:18px 0 6px;color:{muted}}}.row{{display:flex;flex-wrap:wrap;gap:8px;align-items:end;margin:8px 0}}.row>label,.row>input{{flex:1 1 140px;margin:0}}.row .b,.b.small{{width:auto;padding:0 16px;margin:0}}.two{{display:grid;grid-template-columns:repeat(auto-fit,minmax(200px,1fr));gap:4px 8px}}\
select{{height:42px;max-width:100%;border:0;border-radius:14px;padding:0 12px;font:inherit;color:{text};background:{veil}}}input.no{{outline:2px solid {danger}}}button.small{{width:42px;height:42px;border-radius:21px;justify-content:center;background:{veil}}}button.small.b{{width:auto}}button:disabled{{opacity:.4}}.link{{padding:8px 0;border-bottom:1px solid {border}}}.in .c{{align-items:center;padding:6px 0}}.in .c input{{width:46px;height:34px;margin:0;padding:3px}}\
.t{{white-space:pre-wrap;overflow-wrap:anywhere;max-height:40vh;overflow:auto;padding:12px 14px;margin:0 0 6px;border-radius:14px;background:{veil};user-select:text;-webkit-user-select:text;cursor:text}}.cards{{display:grid;grid-template-columns:repeat(auto-fill,minmax(200px,1fr));gap:10px}}.card{{display:block;border:1px solid {border};border-radius:16px;padding:8px}}.card:hover,.card:focus-visible{{outline:2px solid {accent}}}.card span{{display:block;text-align:center;font-size:12.5px}}.pre{{overflow:hidden;max-height:150px;padding:10px;border-radius:10px;background:#fff;color:#1d1f23;user-select:none}}.pre img{{max-width:100%}}.card .pre{{zoom:.7}}.sure{{padding:4px 14px 10px;border-radius:16px;background:{veil}}}\
@media(prefers-reduced-motion:reduce){{.m,.x{{animation:none}}}}</style><div class=\"z{}\"><div class=\"{}\" role=\"{}\">{}{}{}{}{swatches}{}<div class=\"l\">{fields}</div>{choices}{}</div></div>",
            if self.menu { "" } else { " q" },
            if self.menu && self.top {
                "m top"
            } else if self.menu {
                "m"
            } else if self.inside {
                "x wide"
            } else {
                "x"
            },
            if self.menu { "menu" } else { "dialog" },
            some(&self.heading, "h2", ""),
            some(&self.caption, "p", ""),
            some(&self.text, "div", "t"),
            some(&self.mistake, "p", "no"),
            if self.inside { "<div class=\"in\"></div>" } else { "" },
            some(&self.note, "p", "")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn html(p: Panel) -> String {
        p.html([Color::from_rgb_u8(1, 2, 3); 8])
    }
    #[test]
    fn a_menu_and_a_question() {
        let m = html(Panel {
            menu: true,
            choices: vec![
                choice("7", "i_clock", "Domani <mattina>".into()).hint("8:00".into()),
                Choice { tick: true, ..choice("x", "i_eye", "Sì".into()) },
            ],
            ..Default::default()
        });
        assert!(
            m.contains("class=\"m\" role=\"menu\"")
                && m.contains("data-id=\"7\"")
                && m.contains("Domani &lt;mattina&gt;<small class=\"\">8:00</small>")
                && !m.contains("<h2")
        );
        assert_eq!(m.matches("<svg").count(), 3);
        let b = html(Panel {
            menu: true,
            top: true,
            swatches: vec!["#d32f2f"],
            choices: vec![Choice { font: "Georgia", ..choice("Georgia", "i_text", "Georgia".into()) }],
            ..Default::default()
        });
        assert!(
            b.contains("class=\"m top\"")
                && b.contains("data-id=\"#d32f2f\"")
                && b.contains("background:#d32f2f")
                && b.contains("font-family:Georgia")
        );
        let q = html(Panel {
            heading: "Salvare?".into(),
            fields: vec![Field { id: "giorno", label: "Giorno".into(), value: "\"><b>".into(), kind: "date" }],
            choices: vec![choice("butta", "i_delete", "Butta via".into()).look("red")],
            ..Default::default()
        });
        assert!(
            q.contains("class=\"z q\"")
                && q.contains("role=\"dialog\"")
                && q.contains("class=\"b red\"")
                && q.contains("value=\"&quot;&gt;&lt;b&gt;\"")
                && !q.contains("class=\"no\"")
        );
    }
}

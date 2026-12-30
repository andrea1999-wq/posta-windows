//! Writing a message: new, a reply, forwarded, or a draft taken up again. The same steps as web/src/writing/components/Composer.tsx.
//! The fields are in the window (ui/compose.slint); the text is in a web view of its own, with `editor.js` as its only script.
use crate::{MainWindow, Chip, Ready, panel::{Panel, Field, Choice, choice}, Suggestion, api::{Error, Outcome, q}, app::{App, Run, with, model, then, entry}, uploads::{self, Link}, conversations::{Person, MailRef, Row}, recipients as dest, document::{self, Way}, events, file, sheet::{self, Card, list, s}, state, themes, dates};
use regex::Regex;
use serde_json::{Value, json};
use slint::{ComponentHandle, Timer, TimerMode};
use std::{cell::RefCell, collections::HashMap, path::PathBuf, rc::Rc, sync::{Arc, LazyLock, atomic::{AtomicBool, Ordering}}, time::{Duration, Instant}};
use wry::{DragDropEvent, NewWindowResponse, WebView, WebViewBuilder};
use crate::page::{HITS, Spot, spot, move_to, uncovered};

mod start;
mod opening;
mod fields;
mod menus;
mod bar;
mod files;
mod sending;
mod signature;
mod helping;
mod ready;
#[cfg(test)]
mod tests;

use start::*;
pub use opening::*;
pub use fields::*;
pub use menus::*;
use bar::*;
pub use files::*;
pub use sending::*;
pub use signature::sign;

const EVERY: Duration = Duration::from_secs(10);
#[derive(Clone, Debug, PartialEq)]
struct Newer { via: PathBuf, label: String, weight: u64 }
struct Rises { how_many: usize, weight: u64, done_all: u64, still: Arc<AtomicBool> }
/// What the message starts from.
#[derive(Clone, Debug, Default, PartialEq)]
struct Start { mailbox: String, a: String, cc: String, ccn: String, subject_line: String, html: String, answers: Option<String>, chain: Vec<Value>, draft: Option<Value>, forwarded: Option<Value>, reply_to_of: Option<Value>, old: Vec<Value>, lacking: Vec<String> }
/// Which choice ("" for none) and what was written in the fields.
type Answer = Box<dyn FnOnce(&Rc<App>, &str, &Value)>;
#[derive(Default)]
struct State {
    round: u64, i: Start, /** The text as the page last said it. */ html: String, ready: bool, sending: bool, resumed: bool,
    /** As it was at the start, or at the last draft saved. */ before: String, /** As it was at the last automatic save. */ saved: String, latest: Option<Instant>,
    /** Its automatic save on the server. */ id: String, new_all: Vec<Newer>, linked: Vec<Link>, /** In no draft and no message sent. */ orphans: Vec<String>, rises: Option<Rises>, /** Chosen with the eye; None: not yet. */ pixel: Option<i32>, /** After how many without an answer to be told; 0 never. */ days: i64,
    /** Bytes the attachments can weigh in all with each mailbox; an older server doesn't say it. */ limits: HashMap<String, i64>,
    field: String, found: Vec<Person>, search: u64, waiting: Option<(u64, Box<dyn FnOnce(&Rc<App>)>)>, readings: u64, /** How the text at the cursor looks, as the page last said it. */ look: Value,
    /** A signature is being made, and this is the one. */ signature: Option<Value>,
    /** The recipients already in their boxes: To, Cc, Bcc. What is being written after them is in the window. */ chips: [Vec<String>; 3],
    /** What was asked of the assistant, until it answers. */ help: Option<helping::Asked>,
    /** What to do with the answer to the menu or question open over the text. */ panel: Option<(u64, Answer)>,
}
struct Editore { v: WebView, place: Spot, yes: bool, hits: u8 }
impl Drop for Editore { fn drop(&mut self) { uncovered() } }
thread_local! {
    static S: RefCell<Option<State>> = const { RefCell::new(None) };
    static V: RefCell<Option<Editore>> = const { RefCell::new(None) };
    static T: (Timer, Timer) = Default::default();
}
fn st<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> { S.with_borrow_mut(|s| s.as_mut().map(f)) }
fn js(t: &str) { V.with_borrow(|v| if let Some(v) = v && let Err(e) = v.v.evaluate_script(t) { eprintln!("editore: {e}") }) }
fn text_js(t: &str) -> String { Value::from(t).to_string() }
pub fn at_random() -> String {
    use ring::rand::SecureRandom;
    let mut b = [0u8; 16]; ring::rand::SystemRandom::new().fill(&mut b).expect("numeri a caso");
    b[6] = b[6] & 15 | 64; b[8] = b[8] & 63 | 128;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}
/// For the tour of the screens: the answer to what is open over the text.
#[cfg(debug_assertions)]
pub fn pick(id: &str) { js(&format!("posta.scegli({})", text_js(id))) }
/// For the tour of the screens: how many letters the page has said so far.
#[cfg(debug_assertions)]
pub fn try_out() -> usize { S.with_borrow(|s| s.as_ref().map_or(0, |s| if s.ready { s.html.len() } else { 0 })) }

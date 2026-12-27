use crate::{app::App, conversazioni::{Rif, Riga}};
use std::rc::Rc;
pub fn nuovo(_: &Rc<App>) {}
pub fn a_chi(_: &Rc<App>, _: &str) {}
pub fn bozza(_: &Rc<App>, _: &Rif) {}
pub fn rispondi(_: &Rc<App>, _: &str, _: &Riga) {}
pub fn aperto() -> bool { false }

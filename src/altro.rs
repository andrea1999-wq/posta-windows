use crate::app::App;
use std::rc::Rc;
pub fn apri(_: &Rc<App>, _: &str) {}
pub fn chiudi(_: &Rc<App>) {}
#[cfg(debug_assertions)]
pub fn prova(_: &Rc<App>, _: &str, _: &str) {}

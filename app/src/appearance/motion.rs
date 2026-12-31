//! What appears and what goes away in the lists, without redrawing the rest: a new row opens and fades in, a removed one closes first.
use slint::{Model, VecModel};
use std::{collections::HashSet, rc::Rc, time::Duration};

pub trait Moving: Clone + PartialEq + 'static {
    /// Two versions of the same row have the same one.
    fn key(&self) -> String;
    fn fresh(&mut self) -> &mut bool;
    fn leaving(&mut self) -> &mut bool;
}
/// `few`: with more changes than this at once, it all happens without movement. True: something is still moving, see `settle`.
pub fn sync<T: Moving>(m: &VecModel<T>, new: Vec<T>, few: usize) -> bool {
    if m.row_count() == 0 || new.is_empty() {
        m.set_vec(new);
        return false;
    }
    let keys: HashSet<String> = new.iter().map(|x| x.key()).collect();
    let before: Vec<(String, bool)> = m.iter().map(|mut x| (x.key(), *x.leaving())).collect();
    let present: HashSet<&String> = before.iter().filter(|x| !x.1).map(|x| &x.0).collect();
    let (gone, come) =
        (present.iter().filter(|k| !keys.contains(**k)).count(), keys.iter().filter(|k| !present.contains(k)).count());
    if gone + come > few {
        m.set_vec(new);
        return false;
    }
    for (n, (k, leaving)) in before.iter().enumerate().rev() {
        if keys.contains(k) {
            if *leaving {
                m.remove(n);
            }
        } else if !leaving && let Some(mut x) = m.row_data(n) {
            *x.leaving() = true;
            m.set_row_data(n, x)
        }
    }
    let mut p = 0;
    for mut x in new {
        while m.row_data(p).is_some_and(|mut y| *y.leaving()) {
            p += 1
        }
        let k = x.key();
        match (p..m.row_count()).find(|n| m.row_data(*n).is_some_and(|y| y.key() == k)) {
            Some(n) if n == p => {
                if m.row_data(p).as_ref() != Some(&x) {
                    m.set_row_data(p, x)
                }
            }
            Some(n) => {
                m.remove(n);
                m.insert(p, x)
            }
            None => {
                *x.fresh() = true;
                m.insert(p, x)
            }
        }
        p += 1;
    }
    gone + come > 0
}
/// The second half of the movement: the new ones open, and what has closed goes.
pub fn settle<T: Moving>(m: &Rc<VecModel<T>>) {
    let (a, b) = (m.clone(), m.clone());
    slint::Timer::single_shot(Duration::from_millis(20), move || open(&a));
    slint::Timer::single_shot(Duration::from_millis(230), move || sweep(&b));
}
fn open<T: Moving>(m: &VecModel<T>) {
    for n in 0..m.row_count() {
        if let Some(mut x) = m.row_data(n)
            && *x.fresh()
        {
            *x.fresh() = false;
            m.set_row_data(n, x)
        }
    }
}
fn sweep<T: Moving>(m: &VecModel<T>) {
    for n in (0..m.row_count()).rev() {
        if m.row_data(n).is_some_and(|mut x| *x.leaving()) {
            m.remove(n);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Clone, PartialEq, Debug)]
    struct X(&'static str, u8, bool, bool);
    impl Moving for X {
        fn key(&self) -> String {
            self.0.into()
        }
        fn fresh(&mut self) -> &mut bool {
            &mut self.2
        }
        fn leaving(&mut self) -> &mut bool {
            &mut self.3
        }
    }
    fn x(k: &'static str) -> X {
        X(k, 0, false, false)
    }
    fn seen(m: &VecModel<X>) -> String {
        m.iter()
            .map(|x| format!("{}{}{}", x.0, if x.2 { "+" } else { "" }, if x.3 { "-" } else { "" }))
            .collect::<Vec<_>>()
            .join(" ")
    }
    #[test]
    fn come_and_gone() {
        let m = VecModel::from(vec![]);
        assert!(!sync(&m, vec![x("a"), x("b"), x("c")], 5));
        assert_eq!(seen(&m), "a b c");
        assert!(sync(&m, vec![x("n"), x("a"), x("c")], 5));
        assert_eq!(seen(&m), "n+ a b- c");
        // Another drawing while they are still moving.
        assert!(!sync(&m, vec![x("n"), X("a", 7, false, false), x("c")], 5));
        assert_eq!(seen(&m), "n a b- c");
        assert_eq!(m.row_data(1).unwrap().1, 7);
        sweep(&m);
        assert_eq!(seen(&m), "n a c");
        assert!(!sync(&m, vec![x("c"), x("n"), x("a")], 5));
        assert_eq!(seen(&m), "c n a");
        assert!(sync(&m, vec![x("c"), x("z"), x("a")], 5));
        open(&m);
        assert_eq!(seen(&m), "c n- z a");
        // Back before it had gone.
        assert!(sync(&m, vec![x("c"), x("n"), x("a")], 5));
        sweep(&m);
        assert_eq!(seen(&m), "c n+ a");
        assert!(!sync(&m, vec![x("1"), x("2"), x("3")], 5));
        assert_eq!(seen(&m), "1 2 3");
        sync(&m, vec![], 5);
        assert_eq!(m.row_count(), 0);
    }
}

//! The reminders of an event, as web/src/calendar/reminders.ts: minutes before the start; of a whole day, before its midnight
//! (negative: during the day itself).
use crate::{
    app::App,
    sheet::{Card, Entry},
};
use serde_json::Value;
use std::rc::Rc;

/// As many as the server keeps.
pub const MOST: usize = 5;
const TIMED: [i64; 10] = [0, 5, 10, 15, 30, 60, 120, 1440, 2880, 10_080];
/// At nine in the morning.
const WHOLE: [i64; 4] = [-540, 900, 2340, 9540];

/// Those of a new event, chosen in the settings. None: the server is older and doesn't know them.
pub fn usual(alerts: &Value, whole: bool) -> Option<Vec<i64>> {
    alerts[if whole { "allDay" } else { "timed" }].as_array().map(|l| l.iter().filter_map(Value::as_i64).collect())
}
pub fn name(n: i64, whole: bool) -> String {
    if whole {
        // Which midnight it's counted from, and the time after it.
        let days = n.div_euclid(1440) + (n.rem_euclid(1440) > 0) as i64;
        let left = days * 1440 - n;
        let at = format!("{:02}:{:02}", left / 60, left % 60);
        return match days {
            d if d <= 0 => tr!("Il giorno stesso alle {0}", at),
            1 => tr!("Il giorno prima alle {0}", at),
            d => tr!("{0} giorni prima alle {1}", d, at),
        };
    }
    match n {
        0 => tr!("All'inizio"),
        n if n < 0 => tr!("{0} minuti dopo l'inizio", -n),
        1440 => tr!("Un giorno prima"),
        n if n % 1440 == 0 => tr!("{0} giorni prima", n / 1440),
        60 => tr!("Un'ora prima"),
        n if n % 60 == 0 => tr!("{0} ore prima", n / 60),
        1 => tr!("Un minuto prima"),
        n => tr!("{0} minuti prima", n),
    }
}
/// The rows with those chosen, to take off, and the menu to add one. `f` gets the new list.
pub fn push(c: &mut Card, heading: String, whole: bool, now: &[i64], f: impl Fn(&Rc<App>, Vec<i64>) + 'static) {
    let f = Rc::new(f);
    c.heading(heading);
    for n in now {
        let (l, f): (Vec<i64>, _) = (now.iter().copied().filter(|x| x != n).collect(), f.clone());
        c.entry(Entry::of(name(*n, whole)).glyph("i_bell").with("i_close", tr!("Togli"), move |a| f(a, l.clone())));
    }
    if now.len() >= MOST {
        return;
    }
    let free = if whole { &WHOLE[..] } else { &TIMED[..] }
        .iter()
        .filter(|n| !now.contains(n))
        .map(|n| (n.to_string(), name(*n, whole)))
        .collect();
    let l = now.to_vec();
    c.chosen(
        if now.is_empty() { tr!("Nessuno: aggiungine uno…") } else { tr!("Aggiungine un altro…") },
        free,
        "",
        move |a, k| {
            let mut l = l.clone();
            l.extend(k.parse::<i64>());
            l.sort();
            f(a, l)
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        for (n, whole, t) in [
            (0, false, "All'inizio"),
            (30, false, "30 minuti prima"),
            (60, false, "Un'ora prima"),
            (120, false, "2 ore prima"),
            (2880, false, "2 giorni prima"),
            (-540, true, "Il giorno stesso alle 09:00"),
            (900, true, "Il giorno prima alle 09:00"),
            (2340, true, "2 giorni prima alle 09:00"),
            (0, true, "Il giorno stesso alle 00:00"),
        ] {
            assert_eq!(name(n, whole), t)
        }
        let alerts = serde_json::json!({"timed": [30], "allDay": [900]});
        assert_eq!(
            (usual(&alerts, false), usual(&alerts, true), usual(&Value::Null, true)),
            (Some(vec![30]), Some(vec![900]), None)
        );
    }
}

//! The wait between "Send" and the message leaving, as on the site and on the phone.
use std::time::Duration;

/// Never more than the chosen wait, even if this computer's clock is behind.
pub fn left(ms: i64, chosen: i64) -> Duration {
    Duration::from_millis(ms.clamp(1000, chosen.max(1) * 1000) as u64)
}
/// "Sending in 12 seconds", or "in 1:05 minutes".
pub fn said(left: Duration) -> String {
    match left.as_millis().div_ceil(1000) {
        0 | 1 => tr!("Parte fra 1 secondo"),
        s @ 2..=60 => tr!("Parte fra {0} secondi", s),
        s => tr!("Parte fra {0} minuti", format!("{}:{:02}", s / 60, s % 60)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_seconds_go_by() {
        let t = |ms: u64| said(Duration::from_millis(ms));
        assert_eq!(
            [t(10_000), t(9_001), t(9_000), t(900)],
            ["Parte fra 10 secondi", "Parte fra 10 secondi", "Parte fra 9 secondi", "Parte fra 1 secondo"]
        );
        assert_eq!(
            [t(60_000), t(61_000), t(600_000)],
            ["Parte fra 60 secondi", "Parte fra 1:01 minuti", "Parte fra 10:00 minuti"]
        );
        // The clock of the computer is an hour behind, or ahead.
        assert_eq!(
            (left(3_610_000, 10), left(-3_590_000, 10), left(4_200, 10)),
            (Duration::from_secs(10), Duration::from_secs(1), Duration::from_millis(4_200))
        );
    }
}

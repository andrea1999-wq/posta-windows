//! The inbox divided into People, Notifications and Newsletters, with what was already read below: as webui/web/src/list/smart.ts.
use crate::conversations::{MailRef, Row};
use std::collections::HashSet;

pub const GROUPS: [&str; 4] = ["person", "notification", "newsletter", "seen"];
pub fn label(id: &str) -> String {
    match id {
        "person" => tr!("Persone"),
        "notification" => tr!("Notifiche"),
        "newsletter" => tr!("Newsletter"),
        _ => tr!("Già letti"),
    }
}
/// A conversation you replied to is from people, whoever writes.
fn category(r: &Row) -> &'static str {
    if r.thread.iter().any(|m| m.mail_ref.folder != r.lead.mail_ref.folder) {
        return GROUPS[0];
    }
    GROUPS[..3].iter().find(|g| **g == r.lead.category).copied().unwrap_or(GROUPS[0])
}
/// The rows in their new order, and where each group begins. `keep`: those read while looking at this list stay in place, so it doesn't jump.
pub fn divide(rows: Vec<Row>, keep: &HashSet<MailRef>) -> (Vec<Row>, Vec<(usize, &'static str)>) {
    let mut groups: [Vec<Row>; 4] = Default::default();
    for r in rows {
        let id =
            if !r.is_read() || r.members.iter().any(|m| keep.contains(&m.mail_ref)) { category(&r) } else { GROUPS[3] };
        groups[GROUPS.iter().position(|g| *g == id).unwrap_or(0)].push(r);
    }
    let (mut all, mut starts) = (vec![], vec![]);
    for (g, id) in groups.into_iter().zip(GROUPS) {
        if !g.is_empty() {
            starts.push((all.len(), id));
            all.extend(g)
        }
    }
    (all, starts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversations::Message;
    fn row(uid: i64, category: &str, seen: bool) -> Row {
        Row::alone(Message {
            mail_ref: MailRef { account_id: "a".into(), folder: "INBOX".into(), uid, uid_validity: "1".into() },
            category: category.into(),
            seen,
            ..Default::default()
        })
    }
    #[test]
    fn in_groups() {
        let mut answered = row(5, "newsletter", false);
        let mut mine = answered.lead.clone();
        mine.mail_ref.folder = "Sent".into();
        answered.thread.push(mine);
        let l = vec![
            row(1, "newsletter", false),
            row(2, "person", true),
            row(3, "", false),
            row(4, "newsletter", true),
            answered,
        ];
        let keep = HashSet::from([l[3].lead.mail_ref.clone()]);
        let (rows, starts) = divide(l, &keep);
        assert_eq!(rows.iter().map(|r| r.lead.mail_ref.uid).collect::<Vec<_>>(), [3, 5, 1, 4, 2]);
        assert_eq!(starts, [(0, "person"), (2, "newsletter"), (4, "seen")]);
        assert_eq!(divide(vec![], &keep).1, []);
    }
}

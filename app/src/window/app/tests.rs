use super::*;
#[test]
fn the_same_one_isnt_opened_again() {
    let m =
        |uid| crate::conversations::Message { mail_ref: MailRef { uid, ..Default::default() }, ..Default::default() };
    let one = Row::alone(m(1));
    assert!(same_open(&one, &Row::alone(m(1))) && !same_open(&one, &Row::alone(m(2))));
    // A reply arrived in the meantime: it's opened again, with the new one.
    let mut two = Row::alone(m(1));
    two.thread.push(m(3));
    assert!(!same_open(&one, &two));
}
#[test]
fn attachments_with_a_virus() {
    let l = ["a.pdf".to_string(), "b.doc".to_string()];
    assert_eq!(blocked(Some(&json!({"blocked": ["b.doc"]})), &l), ["b.doc"]);
    assert_eq!(["ok", "warning", "danger"].map(|x| opens_by_itself(&json!({"verdict": x}))), [false, true, true]);
    assert!(blocked(Some(&json!({"verdict": "ok"})), &l).is_empty() && blocked(None, &l).is_empty());
}
#[test]
fn window_on_the_screen() {
    let s = (1920, 1080);
    assert_eq!(right_spot((900, 500), (1280, 820), (0, 0), s), Some((640, 200)));
    assert_eq!(right_spot((100, 50), (1280, 820), (0, 0), s), Some((100, 50)));
    assert_eq!(right_spot((0, 0), (1280, 820), (-1920, 0), s), Some((-1280, 0)));
    assert_eq!(right_spot((0, 0), (1280, 820), (0, 0), (1024, 768)), None);
}

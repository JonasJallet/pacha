use pacha_core::brain::Action;
use pacha_core::engine::Verdict;
use pacha_core::ids::{Nickname, RequestId, SessionId};
use serde_json::{json, to_value};

#[test]
fn identifiers_are_written_as_plain_text() {
    assert_eq!(
        to_value(SessionId::from("abcd-0123")).unwrap(),
        json!("abcd-0123")
    );
    assert_eq!(to_value(RequestId::from("r1")).unwrap(), json!("r1"));
    let nickname = Nickname::read("Boutique\u{85}").unwrap();
    assert_eq!(nickname.as_str().chars().count(), 9);
    assert_eq!(to_value(&nickname).unwrap(), json!("Boutique\u{85}"));
    let decide = Action::Decide {
        request_id: "r1".into(),
        value: Verdict::Allow,
    };
    assert_eq!(
        to_value(decide).unwrap(),
        json!({"type": "decide", "requestId": "r1", "value": "allow"})
    );
}

#[test]
fn only_a_plain_session_id_names_a_file() {
    let names = |id: &str| SessionId::from(id).names_a_file();
    assert!(names("0123-abc"));
    assert!(names(&"F".repeat(64)));
    assert!(!names("0123-ab"));
    assert!(!names(&"f".repeat(65)));
    assert!(!names("../x"));
    assert!(!names("../../ab"));
    assert!(!names("0123abcg"));
    assert!(!names("0123abcé"));
}

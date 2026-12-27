// A separate test binary: the language flag is process-wide.
use yadet_core::api;

#[test]
fn english_texts_after_choosing_the_language() {
    let dir = std::env::temp_dir().join(format!("yadet-en-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let d = dir.to_str().unwrap();
    api::call(d, r#"{"cmd":"set_ui","ui":{"theme":"coral","sound":true,"lang":"en"}}"#);
    api::call(d, r#"{"cmd":"save_person","person":{"name":"Sara","month":10,"day":5,"year":1380}}"#);
    let list = api::call(d, r#"{"cmd":"list","now":"2026-12-26T10:00:00"}"#);
    assert!(list.contains("Today") && list.contains("5 Dey") && list.contains("turns 25"), "{list}");
    let month = api::call(d, r#"{"cmd":"month","system":"gregorian","now":"2026-12-26T10:00:00"}"#);
    assert!(month.contains("December 2026") && month.contains("Azar - Dey 1405"), "{month}");
    let due = api::call(d, r#"{"cmd":"take_local","now":"2026-12-26T10:00:00"}"#);
    assert!(due.contains("It's Sara's birthday today!"), "{due}");
}

use axiom_syntax::decode_string;
use std::borrow::Cow;

#[test]
fn ordinary_literals_borrow_and_escaped_literals_decode_once() {
    let raw = "\"Café α\"";
    let value = decode_string(raw).unwrap();
    assert!(matches!(value, Cow::Borrowed("Café α")));
    assert_eq!(value.as_ptr(), raw[1..].as_ptr());
    assert_eq!(
        decode_string(r#""Caf\u00e9\n\"α\"""#).unwrap(),
        "Café\n\"α\""
    );
    assert_eq!(decode_string(r#""\uD834\uDD1E""#).unwrap(), "𝄞");
    for invalid in [
        "undecode_string",
        r#""\uD834""#,
        r#""\x20""#,
        "\"line\nbreak\"",
    ] {
        assert!(decode_string(invalid).is_err(), "{invalid}");
    }
}

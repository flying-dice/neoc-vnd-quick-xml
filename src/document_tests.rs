//! Unit tests of document.rs, run with Luau embedded (`cargo test --lib --no-default-features`). Kept out of
//! document.rs so that coverage measures the module, not its tests. They are the linked module's tests of what an
//! element reads as (`_legacy/src/lib.rs`).

use sj::json;

use super::{Content, decode_error, has_empty_name, invalid_utf8, unsupported, xml};
use crate::api::{DecodeError, EncodeError};

fn content(text: &str) -> sj::Value {
    let Content(value) = qx::de::from_str(text).unwrap();
    value
}

#[test]
fn content_is_text_or_a_table_and_repeats_are_a_list() {
    assert_eq!(
        content("<r><name>alice</name><age>30</age></r>"),
        json!({ "name": "alice", "age": "30" })
    );
    assert_eq!(content("<r>text</r>"), json!("text"));
    assert_eq!(content("<r/>"), json!({}));
    assert_eq!(content("<r><a/></r>"), json!({ "a": {} }));
    assert_eq!(
        content("<r><a>1</a><b>x</b><a>2</a><a>3</a></r>"),
        json!({ "a": ["1", "2", "3"], "b": "x" })
    );
    assert_eq!(
        content(r#"<r><u id="1"><n>a</n></u><u id="2"/></r>"#),
        json!({ "u": [{ "@id": "1", "n": "a" }, { "@id": "2" }] })
    );
    assert_eq!(
        content(r#"<r id="7">text</r>"#),
        json!({ "@id": "7", "$text": "text" })
    );
    assert_eq!(
        content("<r><a><![CDATA[<raw>]]></a><b>&lt;&amp;</b></r>"),
        json!({ "a": "<raw>", "b": "<&" })
    );
    assert_eq!(
        content("<r><a>x<b>y</b>z</a></r>"),
        json!({ "a": { "$text": ["x", "z"], "b": "y" } })
    );
}

#[test]
fn an_empty_name_is_found_anywhere() {
    assert!(has_empty_name(&json!({ "": 1 })));
    assert!(has_empty_name(&json!({ "a": { "@": "x" } })));
    assert!(has_empty_name(&json!({ "a": [{ "b": { "": 1 } }] })));
    assert!(!has_empty_name(
        &json!({ "a": [{ "@b": "", "$text": "" }] })
    ));
}

#[test]
fn a_tree_is_written_under_its_root_or_refused_with_why() {
    assert_eq!(
        xml("user", &json!({ "@id": "7", "name": "ada" })).unwrap(),
        r#"<user id="7"><name>ada</name></user>"#
    );
    assert_eq!(
        xml("r", &json!([1, 2])).unwrap_err(),
        "an XML document is a table with string keys"
    );
    assert_eq!(xml("", &json!({})).unwrap_err(), "an XML name is not empty");
    assert_eq!(
        xml("r", &json!({ "": 1 })).unwrap_err(),
        "an XML name is not empty"
    );
    assert!(
        xml("r", &json!({ "bad key": 1 }))
            .unwrap_err()
            .contains("is not allowed in an XML name `bad key`")
    );
}

#[test]
fn what_quick_xml_says_is_the_apis_kinds() {
    let error = |text: &str| decode_error(qx::de::from_str::<Content>(text).err().unwrap());
    assert!(matches!(error("<unclosed"), DecodeError::Syntax { .. }));
    assert!(matches!(error(""), DecodeError::UnexpectedEof));
    assert_eq!(
        error(&format!("{}{}", "<a>".repeat(1000), "</a>".repeat(1000))),
        DecodeError::TooDeep { max_depth: 128 }
    );
    assert!(matches!(
        decode_error(qx::DeError::Custom("something else".into())),
        DecodeError::Unsupported { reason } if reason == "something else"
    ));
}

#[test]
fn utf8_and_encode_errors_carry_their_details() {
    let bytes = vec![b'a', b'b', 0xff];
    let error = std::str::from_utf8(&bytes).unwrap_err();
    assert_eq!(invalid_utf8(error), DecodeError::InvalidUtf8 { offset: 2 });
    assert_eq!(
        unsupported("why".into()),
        EncodeError::Unsupported {
            reason: "why".into()
        }
    );
}

#[test]
fn content_reads_text_and_refuses_what_is_neither_text_nor_an_element() {
    use serde::Deserialize;
    use sj::Value;

    let Content(text) = Content::deserialize(Value::String("text".into())).unwrap();
    assert_eq!(text, json!("text"));
    let refused = Content::deserialize(Value::Bool(true)).err().unwrap();
    assert!(
        refused.to_string().contains("XML text or an XML element"),
        "{refused}"
    );
}

#[test]
fn a_decode_error_reads_as_the_read_error_of_its_kind() {
    use crate::api::ReadError;
    for (decode, read) in [
        (
            DecodeError::Syntax { reason: "s".into() },
            ReadError::Syntax { reason: "s".into() },
        ),
        (DecodeError::UnexpectedEof, ReadError::UnexpectedEof),
        (
            DecodeError::TooDeep { max_depth: 3 },
            ReadError::TooDeep { max_depth: 3 },
        ),
        (
            DecodeError::InvalidUtf8 { offset: 4 },
            ReadError::InvalidUtf8 { offset: 4 },
        ),
        (
            DecodeError::Unsupported { reason: "u".into() },
            ReadError::Unsupported { reason: "u".into() },
        ),
    ] {
        assert_eq!(ReadError::from(decode), read);
    }
}

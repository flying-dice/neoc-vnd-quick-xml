//! A document as plain data: what XML text is read into and written from, and the argument `encode` takes.
//!
//! An element is a table: a child element is a key, an attribute a key that starts with `@`, text beside children the
//! key `$text`. An element that holds only text is that text, and elements of one name that repeat are a list.

use std::collections::BTreeMap;

use neoc_module::mlua::{self, Value};
use neoc_module::mlua_ir::{self, FromLuaArg, Live, Registry, Shape, ir::Ty};
use neoc_module::serde::{Options, Slot};
use serde::Serialize;
use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};
use sj::{Map, Value as Tree};

use crate::api::{DecodeError, EncodeError};

/// The key quick-xml gives an element's own text.
const TEXT: &str = "$text";

/// How a document is written: JSON's rules (a table with keys `1` to `n` is a list, a number key is text), nesting
/// limited to what `decode_string` reads back.
pub const ENCODE: Options = Options::JSON;

/// How a document is read onto the Lua stack. quick-xml itself stops at 128 levels of elements, but the Luau tables
/// delivered can be deeper than the XML: elements of one name that repeat become an array, which adds a level of
/// nesting. This limit is on that table and array depth, so a document the parser accepted can still be refused as
/// `unsupported` when converting it exceeds the bridge's limit.
pub const DECODE: Options = Options {
    max_depth: 130,
    ..Options::JSON
};

mlua_ir::unknown_reason!(
    /// Why a value to encode has no declared shape.
    PlainData = "any plain data a script built (tables, strings, numbers, booleans): an XML document holds whatever it is given"
);

/// The argument `encode` and `encode_to` take: a table with string keys, which is what an XML document is. A list,
/// a scalar or anything else is refused as a wrong argument; what is inside the table is checked as it is written.
pub struct Document(pub Value);

impl Shape for Document {
    fn shape(registry: &mut Registry) -> Ty {
        <BTreeMap<String, Live<PlainData>> as Shape>::shape(registry)
    }
}

impl FromLuaArg for Document {
    fn from_lua_arg(value: Value, _: &mlua::Lua) -> Result<Self, String> {
        let Value::Table(table) = &value else {
            return Err(mlua_ir::expected("a table with string keys", &value));
        };
        // Every root key is checked, not just the list part: JSON's rules write a number key as text, so a sparse or
        // non-finite number key (`math.huge` is `inf`) would otherwise become a plausible element name.
        for pair in table.pairs::<Value, Value>() {
            let (key, _) = pair.map_err(|error| error.to_string())?;
            match key {
                Value::String(_) => {}
                Value::Integer(_) | Value::Number(_) => {
                    return Err(mlua_ir::expected(
                        "a table with string keys, not a list",
                        &value,
                    ));
                }
                _ => return Err(mlua_ir::expected("a table with string keys", &value)),
            }
        }
        Ok(Document(value))
    }
}

/// An element's content as plain data: text, or a table of attributes, text and children.
pub struct Content(pub Tree);

impl<'de> Deserialize<'de> for Content {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(ContentVisitor)
    }
}

struct ContentVisitor;

impl<'de> Visitor<'de> for ContentVisitor {
    type Value = Content;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("XML text or an XML element")
    }

    fn visit_str<E>(self, text: &str) -> Result<Content, E> {
        Ok(Content(Tree::String(text.to_owned())))
    }

    fn visit_string<E>(self, text: String) -> Result<Content, E> {
        Ok(Content(Tree::String(text)))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Content, A::Error> {
        // A value read here is never a list itself, so a list under a key is always the repeats so far.
        let mut entries = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            let Content(value) = map.next_value()?;
            match entries.get_mut(&key) {
                None => {
                    entries.insert(key, value);
                }
                Some(Tree::Array(repeats)) => repeats.push(value),
                Some(first) => *first = Tree::Array(vec![first.take(), value]),
            }
        }
        if entries.len() == 1
            && let Some(text) = entries.remove(TEXT)
        {
            return Ok(Content(text));
        }
        Ok(Content(Tree::Object(entries)))
    }
}

/// `true` when `value` has an element or attribute with no name: quick-xml would write `<>`.
fn has_empty_name(value: &Tree) -> bool {
    match value {
        Tree::Object(entries) => entries
            .iter()
            .any(|(key, item)| key.is_empty() || key == "@" || has_empty_name(item)),
        Tree::Array(items) => items.iter().any(has_empty_name),
        _ => false,
    }
}

/// The value in `slot` as a tree. Its objects are sorted maps, so what is written from it has its attributes
/// (`@…`) and text (`$text`) before its child elements, whatever order the table is walked in.
pub fn tree(slot: &Slot) -> Result<Tree, String> {
    slot.serialize(sj::value::Serializer)
        .map_err(|error| error.to_string())
}

/// The XML text of a document's tree under a root element of the given name.
pub fn xml(root: &str, document: &Tree) -> Result<String, String> {
    if !document.is_object() {
        return Err("an XML document is a table with string keys".to_owned());
    }
    if root.is_empty() || has_empty_name(document) {
        return Err("an XML name is not empty".to_owned());
    }
    qx::se::to_string_with_root(root, document).map_err(|error| match error {
        qx::SeError::Unsupported(reason) => reason.into_owned(),
        other => other.to_string(),
    })
}

fn wide(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// What quick-xml said about a text, in the API's terms.
pub fn decode_error(error: qx::DeError) -> DecodeError {
    match error {
        qx::DeError::InvalidXml(invalid) => DecodeError::Syntax {
            reason: invalid.to_string(),
        },
        qx::DeError::UnexpectedEof => DecodeError::UnexpectedEof,
        qx::DeError::TooDeeplyNested(limit) => DecodeError::TooDeep {
            max_depth: wide(limit),
        },
        other => DecodeError::Unsupported {
            reason: other.to_string(),
        },
    }
}

/// The offset a text stops being UTF-8 at, as an error.
pub fn invalid_utf8(error: std::str::Utf8Error) -> DecodeError {
    DecodeError::InvalidUtf8 {
        offset: wide(error.valid_up_to()),
    }
}

/// The error for a value the encoder refused.
pub fn unsupported(reason: String) -> EncodeError {
    EncodeError::Unsupported { reason }
}

#[cfg(all(test, not(feature = "module")))]
#[path = "document_tests.rs"]
mod tests;

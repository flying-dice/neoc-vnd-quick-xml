//! `require("@quick_xml")`: XML text in and out, as a native neoc module over the `quick-xml` crate. It is the
//! `vnd:quick_xml` module of earlier neoc releases (the `_legacy` crate, recoverable from this repository's history)
//! with the same four functions and typed errors.
//!
//! | Function                             | Rust equivalent                                    |
//! |--------------------------------------|----------------------------------------------------|
//! | `decode(reader)`                     | `quick_xml::de::from_str` on all of the reader     |
//! | `decode_string(text)`                | `quick_xml::de::from_str`                          |
//! | `encode(value, options?)`            | `quick_xml::se::to_string_with_root`               |
//! | `encode_to(value, writer, options?)` | `quick_xml::se::to_string_with_root`, written out  |
//!
//! An element is a table: a child element is a key, an attribute a key that starts with `@`, text beside children
//! the key `$text`. An element that holds only text is that text, and elements of one name that repeat are a list.
//! The root element's name is not kept. All text is text: `<age>30</age>` is `"30"`.
//!
//! The API's rules:
//! - Elements of one name that repeat decode to a list, so a list that was encoded reads back.
//! - `encode` takes the root element's name as an option, and a document is a table with string keys: a scalar or a
//!   list as the whole value is refused as an argument.
//! - An empty element or attribute name is an error.
//! - A failure is a typed error, returned as `nil, err`: `DecodeError` (`syntax`, `unexpected_eof`, `too_deep`,
//!   `invalid_utf8`, `unsupported`) and `EncodeError` (`unsupported`).
//! - A value that is not plain data (a function, a buffer anywhere inside, a table that contains itself, nesting past
//!   127 levels, a number that is not finite) cannot be written: `unsupported`.
//! - `decode` and `encode_to` take a `std:io` `Reader` and `Writer` as `@neoc/io` hands them to a script, and any
//!   value with the same methods (`read_all()`, `write(data)`), such as a table of Luau functions; anything else is
//!   refused as an argument. Their failures are `ReadError` and `WriteError`, which add `io` to the kinds above.
//! - A native module cannot yield: a reader or writer is called to completion before the function returns.

// What mlua-ir's macros imply for the module below: a script's value is read before the call, so a function takes it
// owned (`needless_pass_by_value`), and a module is named after what it exposes (`module_inception`).
#![allow(clippy::needless_pass_by_value, clippy::module_inception)]

use neoc_module::{mlua, mlua_ir};

mod document;
mod stream;

/// XML text in and out for neoc, over the `quick-xml` crate.
#[mlua_ir::module("quick_xml")]
mod api {
    use super::document::{self, Content, DECODE, Document, ENCODE};
    use super::stream::{Reader, Writer};
    use super::{mlua, mlua_ir};
    use mlua::Lua;
    use mlua_ir::{Bytes, Live, LuaError, Options};
    use neoc_module::serde as bridge;
    use serde::{Deserialize, Serialize};

    mlua_ir::unknown_reason!(
        /// Why a decoded document has no declared shape.
        XmlText = "whatever the XML text holds: its shape is the text's, not this API's"
    );

    /// Why a text is not an XML document this module reads.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error, LuaError)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    pub enum DecodeError {
        /// The text is not well-formed XML: a tag that is not closed, an end tag that does not match, an entity that
        /// is not known.
        #[error("{reason}")]
        Syntax {
            /// What is wrong.
            reason: String,
        },
        /// The text ends before any element or text.
        #[error("the text holds no XML element")]
        UnexpectedEof,
        /// The elements nest deeper than the parser reads.
        #[error("the elements nest more than {max_depth} levels deep")]
        TooDeep {
            /// The most levels the parser reads.
            max_depth: u32,
        },
        /// The text is not UTF-8.
        #[error("the text is not UTF-8 from byte {offset}")]
        InvalidUtf8 {
            /// How many bytes from the start are valid UTF-8.
            offset: u32,
        },
        /// The text is XML, but holds what plain data cannot.
        #[error("{reason}")]
        Unsupported {
            /// What the parser said.
            reason: String,
        },
    }

    /// Why a value cannot be written as XML.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error, LuaError)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    pub enum EncodeError {
        /// The value holds something XML has no form for: a key (or the root) that is not an XML name, say.
        #[error("{reason}")]
        Unsupported {
            /// What is wrong.
            reason: String,
        },
    }

    /// How `encode` writes a document.
    #[derive(Debug, Clone, Serialize, Deserialize, Options)]
    pub struct EncodeOptions {
        /// The root element's name.
        pub root: String,
    }

    impl Default for EncodeOptions {
        fn default() -> Self {
            Self {
                root: "root".to_owned(),
            }
        }
    }

    /// Why a reader does not give an XML document this module reads.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error, LuaError)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    pub enum ReadError {
        /// The reader failed, or did not give bytes.
        #[error("{reason}")]
        Io {
            /// What the reader said.
            reason: String,
        },
        /// The text is not well-formed XML: a tag that is not closed, an end tag that does not match, an entity that
        /// is not known.
        #[error("{reason}")]
        Syntax {
            /// What is wrong.
            reason: String,
        },
        /// The text ends before any element or text.
        #[error("the text holds no XML element")]
        UnexpectedEof,
        /// The elements nest deeper than the parser reads.
        #[error("the elements nest more than {max_depth} levels deep")]
        TooDeep {
            /// The most levels the parser reads.
            max_depth: u32,
        },
        /// The text is not UTF-8.
        #[error("the text is not UTF-8 from byte {offset}")]
        InvalidUtf8 {
            /// How many bytes from the start are valid UTF-8.
            offset: u32,
        },
        /// The text is XML, but holds what plain data cannot.
        #[error("{reason}")]
        Unsupported {
            /// What the parser said.
            reason: String,
        },
    }

    impl From<DecodeError> for ReadError {
        fn from(error: DecodeError) -> Self {
            match error {
                DecodeError::Syntax { reason } => ReadError::Syntax { reason },
                DecodeError::UnexpectedEof => ReadError::UnexpectedEof,
                DecodeError::TooDeep { max_depth } => ReadError::TooDeep { max_depth },
                DecodeError::InvalidUtf8 { offset } => ReadError::InvalidUtf8 { offset },
                DecodeError::Unsupported { reason } => ReadError::Unsupported { reason },
            }
        }
    }

    /// Why a value was not written to a writer as XML.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error, LuaError)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    pub enum WriteError {
        /// The writer failed.
        #[error("{reason}")]
        Io {
            /// What the writer said.
            reason: String,
        },
        /// The value holds something XML has no form for: a key (or the root) that is not an XML name, say.
        #[error("{reason}")]
        Unsupported {
            /// What is wrong.
            reason: String,
        },
    }

    impl From<EncodeError> for WriteError {
        fn from(error: EncodeError) -> Self {
            match error {
                EncodeError::Unsupported { reason } => WriteError::Unsupported { reason },
            }
        }
    }

    /// Read `reader` to its end with `read_all()` and parse what it gave as an XML document, as `decode_string`
    /// does. The reader is a `std:io` `Reader` or any value with a `read_all()` that returns the bytes, or `nil` and
    /// an error.
    ///
    /// ```luau
    /// local reader = { read_all = function(_self) return "<user><name>ada</name></user>" end }
    /// local doc = assert(quick_xml.decode(reader)) :: { name: string }
    /// assert(doc.name == "ada")
    /// ```
    pub fn decode(lua: &Lua, reader: Reader) -> mlua::Result<Result<Live<XmlText>, ReadError>> {
        match reader.read_all() {
            Err(reason) => Ok(Err(ReadError::Io { reason })),
            Ok(bytes) => read(lua, &bytes).map(|decoded| decoded.map_err(ReadError::from)),
        }
    }

    /// Parse an XML document as plain data: what its root element holds (a table, or the text of a root that holds
    /// only text).
    ///
    /// ```luau
    /// local doc = assert(quick_xml.decode_string('<user id="7"><name>ada</name><tag>a</tag><tag>b</tag></user>'))
    /// local user = doc :: { ["@id"]: string, name: string, tag: { string } } -- this script's own knowledge
    /// assert(user["@id"] == "7" and user.name == "ada" and user.tag[2] == "b")
    /// local _, err = quick_xml.decode_string("<unclosed")
    /// assert(err ~= nil and err.kind == "syntax")
    /// ```
    pub fn decode_string(
        lua: &Lua,
        text: Bytes,
    ) -> mlua::Result<Result<Live<XmlText>, DecodeError>> {
        read(lua, &text.0)
    }

    fn read(lua: &Lua, bytes: &[u8]) -> mlua::Result<Result<Live<XmlText>, DecodeError>> {
        let text = match std::str::from_utf8(bytes) {
            Ok(text) => text,
            Err(error) => return Ok(Err(document::invalid_utf8(error))),
        };
        let Content(tree) = match qx::de::from_str(text) {
            Ok(content) => content,
            Err(error) => return Ok(Err(document::decode_error(error))),
        };
        let pushed = bridge::decode(lua, &DECODE, |push| push.value(tree))?;
        Ok(pushed
            .map(Live::new)
            .map_err(|reason| DecodeError::Unsupported { reason }))
    }

    /// Write a document (a table with string keys) as XML under one root element. A key is a child element, a key
    /// that starts with `@` an attribute, `$text` the element's own text; a list writes its element once per item.
    /// Elements are written with their keys in order, attributes and text first.
    ///
    /// ```luau
    /// local user = { ["@id"] = "7", name = "ada", tag = { "a", "b" } }
    /// assert(quick_xml.encode(user, { root = "user" }) == '<user id="7"><name>ada</name><tag>a</tag><tag>b</tag></user>')
    /// assert(quick_xml.encode({ name = "ada" }) == "<root><name>ada</name></root>")
    /// ```
    pub fn encode(
        lua: &Lua,
        value: Document,
        options: Option<EncodeOptions>,
    ) -> mlua::Result<Result<String, EncodeError>> {
        let root = options.unwrap_or_default().root;
        let walked = bridge::encode(lua, value.0, &ENCODE, |slot| {
            document::tree(slot).and_then(|tree| document::xml(&root, &tree))
        })?;
        Ok(walked.map_err(document::unsupported))
    }

    /// Write a document to `writer` as XML, as `encode` writes it, with one `write(data)` call. The writer is a
    /// `std:io` `Writer` or any value with a `write(data)` that returns `true`, or `nil` and an error. Nothing is
    /// written when the document cannot be encoded.
    ///
    /// ```luau
    /// local written = {}
    /// local writer = { write = function(_self, data) table.insert(written, data) return true end }
    /// assert(quick_xml.encode_to({ result = "ok" }, writer))
    /// assert(table.concat(written) == "<root><result>ok</result></root>")
    /// ```
    pub fn encode_to(
        lua: &Lua,
        value: Document,
        writer: Writer,
        options: Option<EncodeOptions>,
    ) -> mlua::Result<Result<(), WriteError>> {
        match encode(lua, value, options)? {
            Err(error) => Ok(Err(error.into())),
            Ok(text) => Ok(writer
                .write(text)
                .map_err(|reason| WriteError::Io { reason })),
        }
    }
}

neoc_module::module!(quick_xml, api);

#[cfg(all(test, not(feature = "module")))]
#[path = "lib_tests.rs"]
mod tests;

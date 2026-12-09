//! Unit tests of the API in lib.rs, run with Luau embedded (`cargo test --lib --no-default-features`); kept out of
//! lib.rs so that coverage measures the module, not its tests. `neoc_module::module!` adds the declarations and
//! doc-example tests. Most of them are the linked module's tests (`_legacy/src/lib.rs`), carried over to a native
//! module: its reader and writer are values with `read_all` and `write` methods, as neoc hands them to a script.

use neoc_module::mlua::prelude::*;

/// A Luau state with the module as the global `quick_xml`.
fn engine() -> Lua {
    let lua = neoc_module::testing::lua();
    lua.globals()
        .set("quick_xml", crate::quick_xml(&lua).unwrap())
        .unwrap();
    lua
}

/// What a script's code gives back.
fn eval<T: FromLuaMulti>(code: &str) -> T {
    engine().load(code).eval().unwrap()
}

/// A script that must raise: the message it raised with.
fn raised(code: &str) -> String {
    engine()
        .load(code)
        .eval::<LuaValue>()
        .unwrap_err()
        .to_string()
}

#[test]
fn decodes_elements_attributes_and_text() {
    let ok: bool = eval(
        r#"
        local doc, err = quick_xml.decode_string('<?xml version="1.0"?><root><name>alice</name><age>30</age><user id="7"><name>bob</name></user></root>')
        assert(err == nil)
        assert(doc.name == "alice" and doc.age == "30", "all text is text")
        assert(doc.user["@id"] == "7" and doc.user.name == "bob")
        assert(quick_xml.decode_string("<root>only text</root>") == "only text")
        assert(next((assert(quick_xml.decode_string("<root/>")))) == nil)
        assert(assert(quick_xml.decode_string(buffer.fromstring("<r><a>1</a></r>"))).a == "1")
        return true
        "#,
    );
    assert!(ok);
}

#[test]
fn repeated_elements_are_a_list() {
    let ok: bool = eval(
        r#"
        local doc = assert(quick_xml.decode_string("<root><item>a</item><other>x</other><item>b</item><item>c</item></root>"))
        assert(#doc.item == 3 and doc.item[1] == "a" and doc.item[3] == "c" and doc.other == "x")
        local users = assert(quick_xml.decode_string('<root><user id="1"/><user id="2"><name>bob</name></user></root>'))
        return users.user[1]["@id"] == "1" and users.user[2].name == "bob"
        "#,
    );
    assert!(ok);
}

#[test]
fn a_decoded_list_carries_neocs_array_marker() {
    let lua = engine();
    let doc: LuaTable = lua
        .load(r#"return assert(quick_xml.decode_string("<r><a>1</a><a>2</a></r>"))"#)
        .eval()
        .unwrap();
    let list: LuaTable = doc.get("a").unwrap();
    let published: LuaTable = lua
        .named_registry_value(neoc_module::ARRAY_METATABLE)
        .unwrap();
    assert_eq!(list.metatable().unwrap(), published);
}

#[test]
fn invalid_xml_is_a_typed_error() {
    let seen: Vec<String> = eval(
        r#"
        local out = {}
        for _, text in { "<unclosed", "<root><a></root>", "<root><a>", "<root><a>&bogus;</a></root>", "", "<a>\255</a>" } do
            local doc, err = quick_xml.decode_string(text)
            assert(doc == nil and err.op == "quick_xml.decode_string")
            table.insert(out, err.kind)
        end
        local _, bad = quick_xml.decode_string("<a>ok\255</a>")
        assert(bad.offset == 5)
        local _, err = quick_xml.decode_string("<unclosed")
        assert(type(err.reason) == "string")
        table.insert(out, tostring(err))
        return out
        "#,
    );
    assert_eq!(
        seen[..6],
        [
            "syntax",
            "syntax",
            "syntax",
            "syntax",
            "unexpected_eof",
            "invalid_utf8"
        ]
    );
    assert!(
        seen[6].starts_with("quick_xml.decode_string: syntax: syntax error: tag not closed"),
        "{}",
        seen[6]
    );
}

/// quick-xml stops nesting elements at its recursion limit.
#[test]
fn deeply_nested_xml_is_an_error_not_a_stack_overflow() {
    let (kind, max_depth): (String, u32) = eval(
        r#"
        local doc, err = quick_xml.decode_string(("<a>"):rep(100000) .. ("</a>"):rep(100000))
        assert(doc == nil)
        return err.kind, err.max_depth
        "#,
    );
    assert_eq!((kind.as_str(), max_depth), ("too_deep", 128));
}

/// The deepest document quick-xml reads is read onto the Lua stack whole.
#[test]
fn the_deepest_document_that_is_read_reads_back_whole() {
    let (depth, text): (u32, String) = eval(
        r#"
        local doc = assert(quick_xml.decode_string(("<a>"):rep(128) .. ("</a>"):rep(128)))
        local depth = 0
        local node = doc
        while type(node) == "table" and node.a ~= nil do depth += 1 node = node.a end
        local _, past = quick_xml.decode_string(("<a>"):rep(129) .. ("</a>"):rep(129))
        return depth, past.kind
        "#,
    );
    assert_eq!(depth, 127);
    assert_eq!(text, "too_deep");
}

#[test]
fn encodes_a_document() {
    let seen: Vec<String> = eval(
        r#"
        return {
            quick_xml.encode({ name = "dave", age = 42, on = true }),
            quick_xml.encode({ user = { ["@id"] = "7", name = "bob", ["$text"] = "t" } }),
            quick_xml.encode({ item = { 1, 2, 3 }, user = { { n = "a" }, { n = "b" } } }),
            quick_xml.encode({ text = 'x < y & "z"' }),
            quick_xml.encode({}),
            quick_xml.encode({ name = "ada" }, { root = "user" }),
            quick_xml.encode({ ["@id"] = "7" }, { root = "ns:user" }),
            quick_xml.encode({ name = "ada" }, {}),
            quick_xml.encode({ ratio = 1.5, big = 1e15 }),
        }
        "#,
    );
    assert_eq!(
        seen,
        [
            "<root><age>42</age><name>dave</name><on>true</on></root>",
            r#"<root><user id="7">t<name>bob</name></user></root>"#,
            "<root><item>1</item><item>2</item><item>3</item><user><n>a</n></user><user><n>b</n></user></root>",
            r#"<root><text>x &lt; y &amp; "z"</text></root>"#,
            "<root/>",
            "<user><name>ada</name></user>",
            r#"<ns:user id="7"/>"#,
            "<root><name>ada</name></root>",
            "<root><big>1000000000000000</big><ratio>1.5</ratio></root>",
        ]
    );
}

#[test]
fn keys_are_written_in_order_however_many() {
    let text: String = eval(
        r#"
        local doc = {}
        for i = 40, 1, -1 do doc[string.format("k%02d", i)] = i end
        doc["@z"] = "attribute"
        return assert(quick_xml.encode(doc))
        "#,
    );
    assert!(text.starts_with(r#"<root z="attribute"><k01>1</k01><k02>2</k02>"#));
    assert!(text.ends_with("<k40>40</k40></root>"));
}

#[test]
fn round_trips() {
    let ok: bool = eval(
        r#"
        local original = { name = "eve", age = "42", tags = { "a", "b" }, user = { ["@id"] = "7", city = "x" } }
        local decoded = assert(quick_xml.decode_string((assert(quick_xml.encode(original)))))
        return decoded.name == "eve" and decoded.age == "42" and #decoded.tags == 2 and decoded.tags[2] == "b"
            and decoded.user["@id"] == "7" and decoded.user.city == "x"
        "#,
    );
    assert!(ok);
}

#[test]
fn the_most_a_document_may_nest_is_what_reads_back() {
    let (kinds, reason): (Vec<String>, String) = eval(
        r#"
        local function nested(depth)
            local v = { leaf = "x" }
            for _ = 2, depth do v = { a = v } end
            return v
        end
        local text = assert(quick_xml.encode(nested(127)))
        assert(quick_xml.decode_string(text) ~= nil)
        local too_deep, err = quick_xml.encode(nested(128))
        assert(too_deep == nil)
        local _, writer_err = quick_xml.encode_to(nested(128), { write = function() return true end })
        return { err.kind, writer_err.kind }, err.reason
        "#,
    );
    assert_eq!(kinds, ["unsupported", "unsupported"]);
    assert!(reason.contains("nests deeper than 127"), "{reason}");
}

#[test]
fn a_name_that_xml_cannot_write_is_a_typed_error() {
    let reasons: Vec<String> = eval(
        r#"
        local out = {}
        for _, attempt in {
            { { ["bad key"] = 1 } },
            { { ["1"] = 1 } },
            { { [""] = 1 } },
            { { a = { { ["@"] = "x" } } } },
            { { a = 1 }, { root = "" } },
            { { a = 1 }, { root = "bad name" } },
        } do
            local text, err = quick_xml.encode(attempt[1], attempt[2])
            assert(text == nil and err.kind == "unsupported" and err.op == "quick_xml.encode")
            table.insert(out, err.reason)
        end
        return out
        "#,
    );
    assert_eq!(reasons.len(), 6);
    assert!(
        reasons[0].contains("is not allowed in an XML name `bad key`"),
        "{}",
        reasons[0]
    );
    assert!(
        reasons[1].contains("is not allowed at the start of an XML name `1`"),
        "{}",
        reasons[1]
    );
    assert_eq!(reasons[2..5], ["an XML name is not empty"; 3]);
    assert!(reasons[5].contains("`bad name`"), "{}", reasons[5]);
}

#[test]
fn what_xml_has_no_form_for_is_unsupported() {
    let refused: Vec<String> = eval(
        r#"
        local cycle = {}
        cycle.self = cycle
        local out = {}
        for _, value in {
            { f = print },
            { data = buffer.create(2) },
            { root = { data = buffer.create(2) } },
            { n = 0 / 0 },
            { n = math.huge },
            { co = coroutine.create(function() end) },
            cycle,
        } do
            local text, err = quick_xml.encode(value)
            assert(text == nil and err.kind == "unsupported" and err.op == "quick_xml.encode", tostring(text))
            table.insert(out, err.reason)
        end
        return out
        "#,
    );
    assert_eq!(refused.len(), 7);
    assert!(
        refused.iter().all(|reason| !reason.is_empty()),
        "{refused:#?}"
    );
    assert!(refused[1].contains("buffer"), "{refused:#?}");
    assert!(refused[6].contains("nests deeper"), "{refused:#?}");
}

#[test]
fn a_document_is_a_table_with_string_keys() {
    for code in [
        r#"return quick_xml.encode("text")"#,
        "return quick_xml.encode({ 1, 2, 3 })",
        "return quick_xml.encode({ 1, name = 'x' })",
        r#"return quick_xml.encode({ [1.5] = "x" })"#,
        r#"return quick_xml.encode({ [true] = "yes" })"#,
        r#"return quick_xml.encode({ [math.huge] = "x" })"#,
        "return quick_xml.encode(42)",
        "return quick_xml.encode(nil)",
        "return quick_xml.encode(print)",
        r#"return quick_xml.encode({ a = 1 }, { rot = "x" })"#,
        "return quick_xml.encode({ a = 1 }, 'user')",
        "return quick_xml.decode_string(42)",
        "return quick_xml.decode_string(nil)",
    ] {
        let message = raised(code);
        assert!(message.contains("argument #"), "{code}: {message}");
    }
    assert!(
        raised("return quick_xml.encode(nil)").contains("quick_xml.encode: argument #1 'value'")
    );
    assert!(raised("return quick_xml.encode({ 1, 2 })").contains("not a list"));
    assert!(raised("return quick_xml.encode('x')").contains("expected a table with string keys"));
}

#[test]
fn decode_reads_a_reader_to_its_end() {
    let ok: bool = eval(
        r#"
        local function reader(text)
            local rest = text
            return {
                read_all = function(_self)
                    local all = rest
                    rest = ""
                    return all
                end,
            }
        end
        local source = reader('<user id="7"><name>ada</name><tag>a</tag><tag>b</tag></user>')
        local doc, err = quick_xml.decode(source)
        assert(err == nil and source:read_all() == "")
        assert(doc["@id"] == "7" and doc.name == "ada" and doc.tag[2] == "b")
        assert(quick_xml.decode(reader("<a>text</a>")) == "text")
        assert(quick_xml.decode({ read_all = function() return buffer.fromstring("<a>b</a>") end }) == "b")
        return true
        "#,
    );
    assert!(ok);
}

#[test]
fn what_a_reader_gives_can_fail_as_a_text_does_or_with_the_reader() {
    let seen: Vec<String> = eval(
        r#"
        local function reader(text) return { read_all = function() return text end } end
        local doc, syntax = quick_xml.decode(reader("<a><b></a>"))
        assert(doc == nil and syntax.kind == "syntax" and type(syntax.reason) == "string")
        local _, eof = quick_xml.decode(reader(""))
        local _, utf8 = quick_xml.decode(reader("<a>\255</a>"))
        assert(utf8.offset == 3)
        local _, deep = quick_xml.decode(reader(("<a>"):rep(1000)))
        assert(deep.kind == "too_deep" and deep.max_depth == 128)
        local _, failed = quick_xml.decode({ read_all = function() return nil, { message = "the pipe is closed" } end })
        assert(failed.kind == "io" and failed.reason == "the pipe is closed")
        local _, text_error = quick_xml.decode({ read_all = function() return nil, "no such file" end })
        assert(text_error.reason == "no such file")
        local _, nameless = quick_xml.decode({ read_all = function() return nil, {} end })
        assert(nameless.reason == "failed")
        local _, raised = quick_xml.decode({ read_all = function() error("reader exploded") end })
        assert(raised.kind == "io" and raised.reason:find("reader exploded", 1, true))
        local _, neither = quick_xml.decode({ read_all = function() return 42 end })
        assert(neither.kind == "io" and neither.reason == "read_all gave neither bytes nor an error")
        local _, bare = quick_xml.decode({ read_all = function() return nil, 7 end })
        assert(bare.reason == "failed")
        -- what follows the first element is not read, as quick-xml does not read it
        assert(assert(quick_xml.decode(reader("<a><b>1</b></a><c/>"))).b == "1")
        return { syntax.op, eof.kind, utf8.kind, tostring(failed) }
        "#,
    );
    assert_eq!(
        seen,
        [
            "quick_xml.decode",
            "unexpected_eof",
            "invalid_utf8",
            "quick_xml.decode: io: the pipe is closed"
        ]
    );
}

#[test]
fn encode_to_writes_what_encode_gives() {
    let (ok, written): (bool, String) = eval(
        r#"
        local written = {}
        local writer = { write = function(_self, data) table.insert(written, data) return true end }
        local ok, err = quick_xml.encode_to({ result = "ok" }, writer)
        assert(ok == true and err == nil)
        return quick_xml.encode_to({ ["@id"] = "7", name = "ada" }, writer, { root = "user" }), table.concat(written)
        "#,
    );
    assert!(ok);
    assert_eq!(
        written,
        "<root><result>ok</result></root><user id=\"7\"><name>ada</name></user>"
    );
}

#[test]
fn encode_to_fails_typed_and_writes_nothing_it_cannot_encode() {
    let (seen, writes): (Vec<String>, u32) = eval(
        r#"
        local writes = 0
        local writer = { write = function() writes += 1 return true end }
        local ok, unsupported = quick_xml.encode_to({ [""] = "x" }, writer)
        assert(ok == nil and unsupported.kind == "unsupported")
        local _, buffered = quick_xml.encode_to({ root = { data = buffer.create(2) } }, writer)
        assert(buffered.kind == "unsupported")
        local _, failed = quick_xml.encode_to({ a = "1" }, { write = function() return nil, { message = "read-only" } end })
        assert(failed.kind == "io" and failed.reason == "read-only")
        local _, raised = quick_xml.encode_to({ a = "1" }, { write = function() error("disk full") end })
        assert(raised.kind == "io" and raised.reason:find("disk full", 1, true))
        local _, neither = quick_xml.encode_to({ a = "1" }, { write = function() return 42 end })
        assert(neither.reason == "write gave neither true nor an error")
        assert(not pcall(quick_xml.encode_to, { 1, 2 }, writer))
        assert(not pcall(quick_xml.encode_to, { a = "1" }, writer, { unknown = true }))
        return { unsupported.op, tostring(failed), buffered.op }, writes
        "#,
    );
    assert_eq!(writes, 0, "nothing reaches the writer");
    assert_eq!(
        seen,
        [
            "quick_xml.encode_to",
            "quick_xml.encode_to: io: read-only",
            "quick_xml.encode_to"
        ]
    );
}

#[test]
fn a_reader_is_a_reader_and_a_writer_a_writer() {
    let seen: Vec<String> = eval(
        r#"
        local reader = { read_all = function() return "<a/>" end }
        local writer = { write = function() return true end }
        local ok1, not_reader = pcall(quick_xml.decode, writer)
        local ok2, not_writer = pcall(quick_xml.encode_to, { x = "1" }, reader)
        assert(not ok1 and not ok2 and not pcall(quick_xml.decode, "<a/>") and not pcall(quick_xml.encode_to, { x = "1" }))
        assert(not pcall(quick_xml.decode, { read_all = 1 }))
        assert(not pcall(quick_xml.encode_to, { x = "1" }, { write = true }))
        return { tostring(not_reader), tostring(not_writer) }
        "#,
    );
    assert!(
        seen[0].contains("quick_xml.decode: argument #1 'reader': expected a Reader"),
        "{seen:#?}"
    );
    assert!(
        seen[1].contains("quick_xml.encode_to: argument #2 'writer': expected a Writer"),
        "{seen:#?}"
    );
}

/// A userdata with the methods stands in for a `std:io` `Reader` and `Writer` as neoc hands them to a script.
#[test]
fn a_userdata_with_the_methods_is_a_reader_and_a_writer() {
    struct Source(&'static str);
    impl LuaUserData for Source {
        fn add_methods<M: LuaUserDataMethods<Self>>(methods: &mut M) {
            methods.add_method("read_all", |_, this, ()| Ok(this.0));
        }
    }
    struct Sink;
    impl LuaUserData for Sink {
        fn add_methods<M: LuaUserDataMethods<Self>>(methods: &mut M) {
            methods.add_method("write", |lua, _, data: String| {
                lua.globals().set("written", data)?;
                Ok(true)
            });
        }
    }
    let lua = engine();
    lua.globals()
        .set(
            "source",
            lua.create_userdata(Source("<r><x>1</x></r>")).unwrap(),
        )
        .unwrap();
    lua.globals()
        .set("sink", lua.create_userdata(Sink).unwrap())
        .unwrap();
    let (read, written): (bool, String) = lua
        .load(
            r#"
            local doc = assert(quick_xml.decode(source))
            assert(quick_xml.encode_to({ y = "true" }, sink))
            return doc.x == "1", written
            "#,
        )
        .eval()
        .unwrap();
    assert!(read);
    assert_eq!(written, "<root><y>true</y></root>");
    let message = lua
        .load("return quick_xml.decode(sink)")
        .eval::<LuaValue>()
        .unwrap_err()
        .to_string();
    assert!(message.contains("expected a Reader"), "{message}");
}

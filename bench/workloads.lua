-- The documents quick_xml is measured and specified with, defined once. Plain Lua that runs unchanged under neoc
-- (Luau) and Lute (Luau): bench.lua and bench.lute.luau time decoding and encoding them, benches/units.rs counts the
-- instructions of the same calls, and sizes.feature round-trips documents from 4 KB to 5 MB.
--
-- A document is in the form `encode` writes: attributes before children, children in the order of their names with
-- repeats together, text escaped as quick-xml escapes it. So a document decoded and encoded again is the same text.
local workloads = {}

-- One record holding every kind of XML content this module reads and writes: attributes, an empty element, text with
-- entities and non-ASCII, a repeated element (a list), and nesting that ends in an element with an attribute and
-- text.
local record = '<record id="%d" kind="%s"><empty/><n>-%d</n><name>item-%d</name>'
    .. '<note>Zoë &amp; &lt;quoted&gt; "text" ✓</note><tag>a</tag><tag>b</tag><tag>c</tag>'
    .. '<tree><branch><leaf depth="1">x</leaf></branch></tree></record>'

-- An XML document of at least `bytes` bytes: <root>...</root>, repeating the record.
function workloads.document(bytes)
    local records, size = { "<root>" }, 6
    local i = 0
    while size < bytes or i < 2 do
        i = i + 1
        local text = string.format(record, i, i % 2 == 0 and "a" or "b", i, i)
        records[#records + 1] = text
        size = size + #text
    end
    records[#records + 1] = "</root>"
    return table.concat(records)
end

-- The documents the benches time: small enough that the cost of a call shows, large enough that the cost per value
-- does.
workloads.sizes = { small = 4 * 1024, large = 512 * 1024 }

return workloads

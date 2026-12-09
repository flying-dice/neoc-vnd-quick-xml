-- quick_xml's operations for the kit's bench: this module under neoc against a reference script on Lute (see
-- bench.lute.luau and kit.toml). Both have decode_string(text) and encode(value) in one form, so the same calls run on both
-- sides, over the documents in workloads.lua.
local harness = require("harness")
local workloads = require("workloads")
local quick_xml = require("quick_xml")

local operations = {}
for _, size in ipairs({ "small", "large" }) do
    local text = workloads.document(workloads.sizes[size])
    local document = assert(quick_xml.decode_string(text))
    table.insert(operations, { name = "decode_" .. size, fn = quick_xml.decode_string, input = text })
    table.insert(operations, {
        name = "encode_" .. size,
        fn = quick_xml.encode,
        input = document,
        check = function(written)
            assert(written == text, "encode did not write the document it was given")
            return written
        end,
    })
end
harness.run(operations)

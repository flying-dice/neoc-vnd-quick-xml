-- quick_xml's Lute reference: the same operations as bench.lua, done by a pure-Luau XML reader and writer that this file
-- holds, over the same documents. Lute (v1.0.0) and OpenResty ship no XML library, so there is no published one to
-- compare with here: this reference is a straightforward Luau implementation of the same document shape (an element is
-- a table, `@name` an attribute, `$text` the text beside children, repeats a list, the root's name dropped), written
-- for this bench and checked against the module's results by the kit. It reads and writes the documents of
-- workloads.lua, which have no comments, processing instructions, DOCTYPE or namespaces; it is not a general parser.
-- Lute hands a script its arguments through @lute/process, so the script passes them to the harness.
local harness = require("./harness")
local workloads = require("./workloads")
local process = require("@lute/process")

local ENTITIES: { [string]: string } = { lt = "<", gt = ">", amp = "&", quot = '"', apos = "'" }

local function unescape(text: string): string
	if not string.find(text, "&", 1, true) then
		return text
	end
	return (
		string.gsub(text, "&(#?%w+);", function(entity: string): string?
			if string.sub(entity, 1, 2) == "#x" then
				return utf8.char(tonumber(string.sub(entity, 3), 16) :: number)
			elseif string.sub(entity, 1, 1) == "#" then
				return utf8.char(tonumber(string.sub(entity, 2)) :: number)
			end
			return ENTITIES[entity]
		end)
	)
end

type Element = { name: string, entries: { [string]: any }, texts: { string }, children: number }

-- What an element holds once it is closed: text when it holds only text, else a table.
local function finish(element: Element): any
	local texts = element.texts
	if next(element.entries) == nil then
		return if #texts == 0 then {} else (if #texts == 1 then texts[1] else { ["$text"] = texts })
	end
	if #texts == 1 then
		element.entries["$text"] = texts[1]
	elseif #texts > 1 then
		element.entries["$text"] = texts
	end
	return element.entries
end

local function add(entries: { [string]: any }, key: string, value: any)
	local seen = entries[key]
	if seen == nil then
		entries[key] = value
	elseif type(seen) == "table" and getmetatable(seen) == "list" then
		table.insert(seen, value)
	else
		entries[key] = setmetatable({ seen, value }, { __metatable = "list" })
	end
end

local function decode(text: string): any
	local stack: { Element } = { { name = "", entries = {}, texts = {}, children = 0 } }
	local pos = 1
	local length = #text
	while pos <= length do
		local open = string.find(text, "<", pos, true)
		if open == nil then
			break
		end
		if open > pos then
			local run = string.sub(text, pos, open - 1)
			if string.find(run, "%S") then
				table.insert(stack[#stack].texts, unescape(run))
			end
		end
		if string.sub(text, open, open + 8) == "<![CDATA[" then
			local close = assert(string.find(text, "]]>", open, true))
			table.insert(stack[#stack].texts, string.sub(text, open + 9, close - 1))
			pos = close + 3
		elseif string.sub(text, open, open + 1) == "</" then
			local close = assert(string.find(text, ">", open, true))
			local element = table.remove(stack) :: Element
			local parent = stack[#stack]
			parent.children += 1
			if #stack == 1 then
				return finish(element)
			end
			add(parent.entries, element.name, finish(element))
			pos = close + 1
		else
			local close = assert(string.find(text, ">", open, true))
			local inside = string.sub(text, open + 1, close - 1)
			local empty = string.sub(inside, -1) == "/"
			if empty then
				inside = string.sub(inside, 1, -2)
			end
			local name, rest = string.match(inside, "^([^%s]+)(.*)$")
			local element: Element = { name = name, entries = {}, texts = {}, children = 0 }
			for key, quote, value in string.gmatch(rest, "([^%s=]+)%s*=%s*([\"'])(.-)%2") do
				element.entries["@" .. key] = unescape(value)
			end
			if empty then
				local parent = stack[#stack]
				parent.children += 1
				add(parent.entries, name, finish(element))
			else
				table.insert(stack, element)
			end
			pos = close + 1
		end
	end
	error("the text holds no complete element")
end

-- A decoded list is marked by a metatable of its own here; the harness compares plain data, so it is stripped.
local function plain(value: any): any
	if type(value) ~= "table" then
		return value
	end
	local copy = {}
	for key, item in value do
		copy[key] = plain(item)
	end
	return copy
end

local function escape(text: string, attribute: boolean): string
	text = string.gsub(text, "&", "&amp;")
	text = string.gsub(text, "<", "&lt;")
	text = string.gsub(text, ">", "&gt;")
	if attribute then
		text = string.gsub(text, '"', "&quot;")
	end
	return text
end

local function scalar(value: any): string
	if type(value) == "number" then
		return if value == math.floor(value) then string.format("%d", value) else tostring(value)
	end
	return tostring(value)
end

local write

-- One element named `name` holding `value`: text, or a table of attributes, text and children.
local function element(out: { string }, name: string, value: any)
	if type(value) ~= "table" then
		local text = scalar(value)
		if text == "" then
			table.insert(out, "<" .. name .. "/>")
		else
			table.insert(out, "<" .. name .. ">" .. escape(text, false) .. "</" .. name .. ">")
		end
		return
	end
	local keys = {}
	for key in value do
		table.insert(keys, key)
	end
	table.sort(keys)
	local attributes, body = {}, {}
	for _, key in keys do
		if string.sub(key, 1, 1) == "@" then
			table.insert(attributes, " " .. string.sub(key, 2) .. '="' .. escape(scalar(value[key]), true) .. '"')
		else
			body[#body + 1] = key
		end
	end
	if #body == 0 then
		table.insert(out, "<" .. name .. table.concat(attributes) .. "/>")
		return
	end
	table.insert(out, "<" .. name .. table.concat(attributes) .. ">")
	for _, key in body do
		local item = value[key]
		if key == "$text" then
			if type(item) == "table" then
				for _, run in item do
					table.insert(out, escape(scalar(run), false))
				end
			else
				table.insert(out, escape(scalar(item), false))
			end
		elseif type(item) == "table" and #item > 0 then
			for _, each in item do
				element(out, key, each)
			end
		else
			element(out, key, item)
		end
	end
	table.insert(out, "</" .. name .. ">")
end

local function encode(document: any): string
	local out = {}
	element(out, "root", document)
	return table.concat(out)
end

local operations = {}
for _, size in ipairs({ "small", "large" }) do
	local text = workloads.document(workloads.sizes[size])
	local document = plain(decode(text))
	table.insert(operations, {
		name = "decode_" .. size,
		fn = decode,
		input = text,
		check = plain,
	})
	table.insert(operations, {
		name = "encode_" .. size,
		fn = encode,
		input = document,
		check = function(written: string): string
			assert(written == text, "encode did not write the document it was given")
			return written
		end,
	})
end
harness.run(operations, process.args)

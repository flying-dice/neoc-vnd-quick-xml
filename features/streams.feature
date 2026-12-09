Feature: Read and write XML through a reader and a writer
  As a module developer
  I want to read a document from a std:io Reader and write one to a std:io Writer
  So that I can read a file or a socket, or write to one, without building the text myself

  Scenario: A document is read from a std:io Reader to its end
    When I read <user id="7"><name>ada</name><tag>a</tag><tag>b</tag></user> from a std:io reader
    Then the result is { ["@id"] = "7", name = "ada", tag = { "a", "b" } }

  Scenario: Only what is left of a std:io Reader is read
    When I read the rest of a std:io reader that held a line, then <r><rest>true</rest></r>
    Then the result is { rest = "true" }

  Scenario: Text that is not well-formed XML in a std:io Reader is a syntax error
    When I ask what went wrong reading <a><b></a> from a std:io reader
    Then the result is "syntax"

  Scenario: Text that is not UTF-8 in a std:io Reader says where it stops being UTF-8
    When I ask what went wrong reading text that is not UTF-8 from a std:io reader
    Then the result is "invalid_utf8 at byte 5"

  Scenario: An empty std:io Reader has no element
    When I ask what went wrong reading empty text from a std:io reader
    Then the result is "unexpected_eof"

  Scenario: A std:io Writer is not a Reader
    When I read from a std:io writer
    Then the call raises, saying "argument #1 'reader': expected a Reader"

  Scenario: A document is written to a std:io Writer
    When I write { result = "ok", list = { 1, 2 } } to a std:io writer
    Then the result is "<root><list>1</list><list>2</list><result>ok</result></root>"

  Scenario: A document is written to a std:io Writer under a named root
    When I write { ["@id"] = "7" } to a std:io writer under the root user
    Then the result is '<user id="7"/>'

  Scenario: Nothing is written to a std:io Writer when the value cannot be encoded
    When I write data nested 200 levels deep to a std:io writer, and ask what it kept
    Then the result is "unsupported, nothing written"

  Scenario: A std:io Reader is not a Writer
    When I write { a = "1" } to a std:io reader
    Then the call raises, saying "argument #2 'writer': expected a Writer"

  Scenario: A table of functions stands in for a Reader
    When I call quick_xml.decode({ read_all = function() return '<r><x>1</x><x>2</x></r>' end })
    Then I get the value { x = { "1", "2" } }

  Scenario: A table of functions stands in for a Writer
    When I call (function() local out = {} quick_xml.encode_to({ ok = "true" }, { write = function(_, data) table.insert(out, data) return true end }) return table.concat(out) end)()
    Then I get the value "<root><ok>true</ok></root>"

  Scenario: A reader that reports an error is an io error
    When I ask what went wrong reading from a table whose read_all returns nil and "disk gone"
    Then I get the value "io: disk gone"

  Scenario: A writer that reports an error is an io error
    When I ask what went wrong writing to a table whose write returns nil and "read-only"
    Then I get the value "io: read-only"

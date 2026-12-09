Feature: Know why something cannot be converted
  As a module developer
  I want to be told why text or data cannot be converted, without my script crashing,
  and a mistake in how I call the library to fail loudly
  So that I can handle bad input and fix bad code

  Scenario Outline: Text that is not well-formed XML is reported as a syntax error
    When I ask what went wrong decoding <text>
    Then I get the value "syntax"

    Examples:
      | text                     |
      | <unclosed                |
      | <r><a></r>               |
      | <r><a>                   |
      | <r><a>&bogus;</a></r>    |

  Scenario: Empty text has no element
    When I ask what went wrong decoding empty text
    Then I get the value "unexpected_eof"

  Scenario: Text that is not UTF-8 says where it stops being UTF-8
    When I ask what went wrong decoding text that is not UTF-8
    Then I get the value "invalid_utf8 at byte 5"

  Scenario: Elements nested past the parser's limit are reported with the limit
    When I ask what went wrong decoding a document nested 1000 levels deep
    Then I get the value "too_deep past 128"

  Scenario Outline: A name XML cannot write is reported as unsupported
    When I ask what went wrong encoding <value>
    Then I get the value "unsupported"

    Examples:
      | value                                |
      | { ["bad key"] = 1 }                  |
      | { ["1"] = 1 }                        |
      | { [""] = 1 }                         |
      | { a = { { ["@"] = "x" } } }          |

  Scenario: An empty root name is reported
    When I name the root "" and ask what went wrong encoding { a = 1 }
    Then I get the value "unsupported: an XML name is not empty"

  Scenario Outline: Data XML cannot hold is reported
    When I encode <value>
    Then I get nil and a message mentioning "<reason>"

    Examples:
      | value                            | reason  |
      | { f = function() end }           | function |
      | { n = 0 / 0 }                    | NaN      |
      | { n = math.huge }                | infinity |
      | { co = coroutine.create(function() end) } | thread |
      | { data = buffer.create(2) }      | buffer   |

  Scenario Outline: A document that is not a table with string keys is a programming error
    When I encode <value>
    Then the call raises "argument #1 'value'"

    Examples:
      | value     |
      | "text"    |
      | 42        |
      | { 1, 2 }  |
      | nil       |

  Scenario: Passing something other than text to decode_string is a programming error
    When I pass the number 42 to decode
    Then the call raises "expected a string"

  Scenario: An option that does not exist is a programming error
    When I name the root user and an option that does not exist
    Then the call raises "argument #2 'options'"

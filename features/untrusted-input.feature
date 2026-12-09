Feature: Refuse hostile input safely
  As a module developer handling input I do not control
  I want documents and data that would exhaust the stack refused with a message
  So that a hostile request cannot take my service down

  Scenario: A document nested past the parser's limit is refused
    When I decode a document nested 100000 levels deep
    Then I get nil and a message mentioning "nest"

  Scenario: Data nested past 127 levels is refused
    When I encode data nested 200 levels deep
    Then I get nil and a message mentioning "nests"

  Scenario: A table that contains itself is refused
    When I encode a table that contains itself
    Then I get nil and a message mentioning "nests"

  Scenario: A very long run of unclosed elements is refused without reading it all
    When I decode a document of 100000 unclosed elements
    Then I get nil and a message mentioning "nest"

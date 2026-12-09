Feature: Edit an XML document without corrupting it
  As a module developer
  I want a document I decode and encode again to come back the same
  So that I can read a file or a response, change it, and write it back

  Scenario: A document survives decoding and encoding
    When the XML <root id="7"><name>ada</name><tag>a</tag><tag>b</tag></root> is decoded and encoded again
    Then I get the XML <root id="7"><name>ada</name><tag>a</tag><tag>b</tag></root>

  Scenario: Attributes, text and nesting survive
    When the XML <root><user id="7">t<name>bob</name></user></root> is decoded and encoded again
    Then I get the XML <root><user id="7">t<name>bob</name></user></root>

  Scenario: An empty element stays an empty element
    When the XML <root><empty/><name>ada</name></root> is decoded and encoded again
    Then I get the XML <root><empty/><name>ada</name></root>

  Scenario: Entities survive
    When the XML <root><text>a &lt; b &amp; c</text></root> is decoded and encoded again
    Then I get the XML <root><text>a &lt; b &amp; c</text></root>

  Scenario: Data survives encoding and decoding, as text
    When the value { name = "ada", tags = { "a", "b" }, nested = { depth = "2" } } is encoded and decoded again
    Then I get the value { name = "ada", tags = { "a", "b" }, nested = { depth = "2" } }

  Scenario: A number comes back as the text it was written as
    When the value { age = 42 } is encoded and decoded again
    Then I get the value { age = "42" }

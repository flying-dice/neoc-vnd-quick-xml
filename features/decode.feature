Feature: Decode XML into my data
  As a module developer
  I want to pass XML text to a library and get plain Luau values back
  So that I can use a feed, a config file or an API response straight away

  Scenario: Child elements become keys of a table
    When I decode <user><name>ada</name><age>36</age></user>
    Then I get the value { name = "ada", age = "36" }

  Scenario: The root element's own name is not kept
    When I decode <anything><name>ada</name></anything>
    Then I get the value { name = "ada" }

  Scenario: An attribute is a key that starts with @
    When I decode <user id="7"><name>ada</name></user>
    Then I get the value { ["@id"] = "7", name = "ada" }

  Scenario: Text beside children is the key $text
    When I decode <note lang="en">hello<b>bold</b></note>
    Then I get the value { ["@lang"] = "en", ["$text"] = "hello", b = "bold" }

  Scenario: An element that holds only text is that text
    When I decode <name>ada</name>
    Then I get the value "ada"

  Scenario: All text is text, numbers and booleans included
    When I decode <r><age>30</age><on>true</on></r>
    Then I get the value { age = "30", on = "true" }

  Scenario: Elements of one name that repeat are a list
    When I decode <r><tag>a</tag><other>x</other><tag>b</tag><tag>c</tag></r>
    Then I get the value { tag = { "a", "b", "c" }, other = "x" }

  Scenario: A list of elements with attributes and children
    When I decode <r><user id="1"/><user id="2"><name>bob</name></user></r>
    Then I get the value { user = { { ["@id"] = "1" }, { ["@id"] = "2", name = "bob" } } }

  Scenario: An empty element is an empty table
    When I decode <r/>
    Then I get the value {}

  Scenario: Entities and CDATA come back as text
    When I decode <r><a><![CDATA[<raw>]]></a><b>&lt;&amp;&#x41;</b></r>
    Then I get the value { a = "<raw>", b = "<&A" }

  Scenario: The XML declaration and comments are skipped
    When I decode <?xml version="1.0"?><!-- note --><r><a>1</a></r>
    Then I get the value { a = "1" }

  Scenario: Text is read from a buffer as well as a string
    When I call quick_xml.decode_string(buffer.fromstring("<r><a>1</a></r>"))
    Then I get the value { a = "1" }

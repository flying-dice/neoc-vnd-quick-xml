Feature: Encode my data as XML
  As a module developer
  I want to pass my Luau data to a library and get XML back
  So that I can send it to an API, write it to a file or log it

  Scenario: A table with names becomes child elements under a root
    When I encode { name = "ada", admin = true }
    Then I get the XML <root><admin>true</admin><name>ada</name></root>

  Scenario: The root element is named by an option
    When I name the root user and encode { name = "ada" }
    Then I get the XML <user><name>ada</name></user>

  Scenario: A key that starts with @ is an attribute and $text is the element's text
    When I encode { user = { ["@id"] = "7", name = "bob", ["$text"] = "t" } }
    Then I get the XML <root><user id="7">t<name>bob</name></user></root>

  Scenario: A list writes its element once per item
    When I encode { item = { 1, 2, 3 }, user = { { n = "a" }, { n = "b" } } }
    Then I get the XML <root><item>1</item><item>2</item><item>3</item><user><n>a</n></user><user><n>b</n></user></root>

  Scenario: Numbers and booleans are written as text
    When I encode { count = 42, ratio = 1.5, on = false }
    Then I get the XML <root><count>42</count><on>false</on><ratio>1.5</ratio></root>

  Scenario: Markup in text is escaped
    When I encode { text = 'x < y & "z"' }
    Then I get the XML <root><text>x &lt; y &amp; "z"</text></root>

  Scenario: Markup in an attribute is escaped, quotes included
    When I encode { ["@title"] = 'say "hi"' }
    Then I get the XML <root title="say &quot;hi&quot;"/>

  Scenario: An empty table is an empty root element
    When I encode {}
    Then I get the XML <root/>

  Scenario: A namespace prefix in a name is kept
    When I name the root ns:user and encode { ["@id"] = "7" }
    Then I get the XML <ns:user id="7"/>

  Scenario: Keys are written in order, whatever order the table holds them in
    When I encode { z = "1", a = "2", m = "3", ["@k"] = "v" }
    Then I get the XML <root k="v"><a>2</a><m>3</m><z>1</z></root>

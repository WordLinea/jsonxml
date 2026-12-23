# jsonxml

Convert XML to a list of dictionaries with text and elements in document order.
Attribute values are strings, including codes like `007`.

```python
from jsonxml import Schema, to_json, to_xml

tree = to_json('<p id="007">Fly <b>due</b> east.</p>')
tree[0]["p"][2]["#text"] = " west."
assert to_xml(tree) == '<p id="007">Fly <b>due</b> west.</p>'

schema = Schema("""<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
  <xs:element name="count" type="xs:positiveInteger"/>
</xs:schema>""")
schema.validate("<count>2</count>")
shape = schema.json_schema()
xml = schema.to_xml(to_json("<count>3</count>"))
```

Pass a self-contained XSD string to `Schema`. Reuse it to validate many XML
documents. Conversion and validation errors raise `ValueError`. JSON Schema
describes the tree structure. Call `validate` or `schema.to_xml` to enforce
XSD 1.1 assertions.

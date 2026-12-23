# jsonxml

Edit XML as a list of Python dictionaries. Text nodes and child elements
stay in document order, even when a sentence contains inline markup.

[Guide](https://github.com/WordLinea/jsonxml/blob/main/docs/guide.md) · [Source](https://github.com/WordLinea/jsonxml) · [License](https://github.com/WordLinea/jsonxml/blob/main/LICENSE)

```sh
python -m pip install jsonxml
```

## Edit mixed content

```python
from jsonxml import to_json, to_xml

tree = to_json('<p id="007">Fly <b>due</b> east.</p>')
tree[0]["p"][2]["#text"] = " west."
assert to_xml(tree) == '<p id="007">Fly <b>due</b> west.</p>'
```

The `:@` dictionary holds attributes. Each key starts with `@_` and each value
is a string, so `tree[0][":@"]["@_id"]` still reads `"007"`.

## Validate with XSD

Compile a self-contained XSD once. Use `validate` for XML you already have
and `schema.to_xml` to validate an edited tree as you serialize it.

```python
from jsonxml import Schema, to_json

schema = Schema("""<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
  <xs:element name="count" type="xs:positiveInteger"/>
</xs:schema>""")
schema.validate("<count>2</count>")
shape = schema.json_schema()
xml = schema.to_xml(to_json("<count>3</count>"))
```

`json_schema()` returns a Draft 2020-12 schema for the JSON structure.
Only the XML checks enforce XSD 1.1 assertions. Invalid XML or a failed
assertion raises `ValueError`.

## Runtime support

Prebuilt wheels target CPython 3.9+ on macOS, Windows and Linux (glibc 2.28+)
for x64 and ARM64. Building from source requires Rust 1.88 or later.

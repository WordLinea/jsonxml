import unittest
from pathlib import Path

from jsonxml import Schema, to_json, to_xml

DATA = Path(__file__).resolve().parents[3] / "tests" / "data"
XSD = (DATA / "paragraph.xsd").read_text(encoding="utf-8")
XML = '<p id="007">往 <b>东</b> 飞 🐦</p>'


class BindingsTest(unittest.TestCase):
    def test_edit_mixed_content(self):
        tree = to_json(XML)
        self.assertEqual(tree[0][":@"]["@_id"], "007")
        self.assertEqual(to_xml(tree), XML)
        tree[0]["p"][2]["#text"] = " & west."
        self.assertEqual(to_xml(tree), '<p id="007">往 <b>东</b> &amp; west.</p>')

    def test_reuse_compiled_schema(self):
        schema = Schema(XSD)
        schema.validate(XML)
        self.assertEqual(
            schema.json_schema()["$schema"], "https://json-schema.org/draft/2020-12/schema"
        )
        invalid = "<p><b/></p>"
        with self.assertRaisesRegex(ValueError, "assertion"):
            schema.validate(invalid)
        with self.assertRaisesRegex(ValueError, "assertion"):
            schema.to_xml(to_json(invalid))
        self.assertEqual(schema.to_xml(to_json(XML)), XML)

    def test_invalid_input(self):
        with self.assertRaises(ValueError):
            to_json("<p>")
        with self.assertRaisesRegex(ValueError, "one root"):
            to_xml([])
        with self.assertRaises(ValueError):
            Schema("<")

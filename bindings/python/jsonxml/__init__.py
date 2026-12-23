"""Convert XML and ordered JSON trees and validate XML with XSD 1.1."""

import json
from typing import Any

from . import _native

__all__ = ["Schema", "to_json", "to_xml"]
Tree = list[dict[str, Any]]


def to_json(xml: str) -> Tree:
    """Parse an XML string into an editable ordered tree."""
    return json.loads(_native.to_json(xml))


def _encode(tree: Tree) -> str:
    return json.dumps(tree, ensure_ascii=False, allow_nan=False, separators=(",", ":"))


def to_xml(tree: Tree) -> str:
    """Serialize an ordered tree to XML."""
    return _native.to_xml(_encode(tree))


class Schema:
    """Compile a self-contained XSD once for repeated validation."""

    def __init__(self, xsd: str) -> None:
        self._schema = _native.Schema(xsd)

    def validate(self, xml: str) -> None:
        """Raise ValueError if the XML fails validation."""
        self._schema.validate(xml)

    def json_schema(self) -> dict[str, Any]:
        """Generate the Draft 2020-12 JSON Schema for the ordered tree."""
        return json.loads(self._schema.json_schema())

    def to_xml(self, tree: Tree) -> str:
        """Serialize the tree and validate the resulting XML."""
        return self._schema.to_xml(_encode(tree))

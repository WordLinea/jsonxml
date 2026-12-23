# Security policy

## Supported versions

Security fixes target the latest published version of each package: `jsonxml`
on crates.io and PyPI, and `jsonxml-rs` on npm. Upgrade to the latest release
before checking whether an issue is still present.

## Report a vulnerability

Use [GitHub private vulnerability reporting](https://github.com/WordLinea/jsonxml/security/advisories/new)
to contact the maintainers privately. Include the affected package and version,
a minimal reproducer, the impact and any relevant environment details. Avoid
including credentials, personal information or production documents.

Keep reports and exploit details private while maintainers investigate and
prepare a fix. Ordinary correctness bugs and unsupported XSD features belong
in [Issues](https://github.com/WordLinea/jsonxml/issues/new/choose).

## Processing untrusted documents

Run untrusted XML, JSON and schemas with application-level input-size, time and
memory limits. Schema validation can consume significant resources. Check the
[validation coverage](docs/guide.md#what-each-check-covers) before relying on a
JSON Schema approximation to enforce XML constraints.

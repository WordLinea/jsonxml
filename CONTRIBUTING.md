# Contributing to jsonxml

Small, reproducible reports and focused pull requests are welcome. Participation
is covered by the [code of conduct](CODE_OF_CONDUCT.md).

## Questions and ideas

Use [Discussions](https://github.com/WordLinea/jsonxml/discussions) for usage
questions, integration examples and early design ideas. Use an
[issue](https://github.com/WordLinea/jsonxml/issues/new/choose) for a reproducible
bug or a concrete feature request. For vulnerabilities, follow [SECURITY.md](SECURITY.md).

Include the interface you use, package version, expected result and a minimal
XML, JSON or XSD example. Replace private data with a small synthetic fixture.
For performance reports, include the input size, machine, command and timings.

## Local development

The core requires Rust 1.88 or later. Run from the repository root:

```sh
cargo test --locked
cargo test --locked --example w3c
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
```

Bindings live in a separate Cargo workspace. See the
[binding development guide](bindings/README.md) for Node.js, WebAssembly and
Python setup, builds and installed-package checks. The
[CI workflow](.github/workflows/ci.yml) is the reference for required checks.

## Pull requests

Describe the user-visible problem, the resulting behavior and how you verified
it. Add a focused regression test for behavior changes and update affected
examples or documentation. Keep unrelated changes in separate pull requests.

Use a conventional title such as `fix(xml): preserve attribute values` or
`docs(guide): explain schema reuse`. Keep the core's Rust 1.88 compatibility and
`unsafe_code = "forbid"` policy. Benchmark changes should include reproducible
measurements; see [the benchmark methodology](reports/benchmarks.md).

Contributions are distributed under the repository's [license](LICENSE).

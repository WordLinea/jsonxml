# Build the language bindings

The [TypeScript](js/README.md) and [Python](python/README.md) packages use the
Rust library directly. The examples below run from the repository root with a
stable Rust toolchain.

| Target | Node.js | Python |
| --- | --- | --- |
| Linux · glibc 2.28+ | x64, ARM64 | x64, ARM64 |
| macOS | Intel, Apple silicon | Intel, Apple silicon |
| Windows | x64, ARM64 | x64, ARM64 |
| Browser | WebAssembly via `jsonxml-rs/web` | — |

## TypeScript

Use Node.js 22.13+ and npm. The wasm-bindgen CLI version must match the crate
in `js/Cargo.toml`.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked --bin wasm-bindgen
cd bindings/js
npm ci
npm pack
npm test
```

Install the resulting `jsonxml-rs-*.tgz` with npm in the consuming project.
The archive contains TypeScript declarations, a native Node.js addon for the
build platform, and the portable browser module.

## Python

Use Python 3.9+ in a virtual environment. To build and install directly:

```sh
python -m pip install ./bindings/python
python -m unittest discover -s bindings/python/tests
```

To create a wheel and source distribution, run
`python -m pip install 'maturin>=1.9,<2'`, then run
`maturin build --release --locked --sdist` in `bindings/python`.
The artifacts are written to `bindings/target/wheels`.

## Release builds

The [package workflow](../.github/workflows/bindings.yml) runs on
`release/bindings-*` branches. Each runner loads its Node.js addon and tests
the installed Python wheel. A separate job builds WebAssembly and installs
the Python source distribution. The final job checks the Python metadata
and installs the npm archive assembled from all six addons and WebAssembly.

For a release, the `bindings-v<version>` tag must match both package versions.
The tag runs the same checks, then publishes the tested archives through
the `npm` and `pypi` environments. Each registry trusts the GitHub Actions
identity for `WordLinea/jsonxml`, workflow `bindings.yml`, and its own
environment. The final job installs the exact version from both public
registries and checks an XML round trip without publishing permissions.

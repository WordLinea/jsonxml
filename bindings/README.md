# Build the language bindings

The [TypeScript](js/README.md) and [Python](python/README.md) packages use the
Rust library directly. The examples below run from the repository root with a
stable Rust toolchain. Both packages are available as local builds.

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

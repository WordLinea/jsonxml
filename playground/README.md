# Playground

The [live playground](https://wordlinea.github.io/jsonxml/) runs the repository's
WebAssembly engine in a dedicated worker. Documents stay in browser memory.
Conversion, XSD 1.1 validation and JSON Schema generation share the same engine
as the language bindings. The interface has no JavaScript dependencies.

## Build and preview

Build with Node.js 22+, a stable Rust toolchain, the `wasm32-unknown-unknown`
target and the wasm-bindgen CLI version in [the bindings guide](../bindings/README.md).

```sh
npm run build:web --prefix bindings/js
npm run build --prefix playground
npm test --prefix playground
python3 -m http.server 4173 --directory playground/dist
```

Open `http://localhost:4173`. The static output uses relative paths so it also
works at GitHub Pages' `/jsonxml/` base path. Google Fonts supplies the optional
display fonts; system fonts are used if it is unavailable.

## Deployment

The [Pages workflow](../.github/workflows/pages.yml) builds the engine and runs
the browser-engine tests on pull requests. Pushes to `main` deploy the same
tested output to GitHub Pages. The `github-pages` environment restricts
deployment to `main`.

The playground limits combined document and schema input to 2 MB and stops
operations after eight seconds. Use the library or CLI for larger workloads.
Input is neither persisted nor included in URLs, analytics or network requests.

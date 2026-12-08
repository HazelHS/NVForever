# NVForever QuickJS Script Host (`js_host.wasm`)

Standalone `wasm32-wasip2` component implementing NVForever's unified QuickJS
ES2023+ script host for both `api = "0.1"` and `api = "0.2"` code mods
(`runtime = "js"` and `runtime = "script-host"` with `.js`/`.mjs` scripts).

The compiled, stripped release artifact is checked in at
`crates/fnv-codemod/assets/js_host.wasm` so regular NVForever builds and tests
never require `wasi-sdk` or a C cross-compiler.

## Reproducible Build (`wasi-sdk 34.0`)

Install `wasi-sdk 34.0` (e.g. `C:\path\to\wasi-sdk`) and ensure the
`wasm32-wasip2` Rust target is installed (`rustup target add wasm32-wasip2`).

PowerShell (Windows):

```powershell
$wasi = "C:\path\to\wasi-sdk"
$repo = (Get-Location).Path
$cargoSrc = "$env:USERPROFILE\.cargo\registry\src"

$env:WASI_SDK = $wasi
$env:WASI_SDK_PATH = $wasi
$env:CC_wasm32_wasip2 = "$wasi\bin\wasm32-wasip2-clang.exe"
$env:AR_wasm32_wasip2 = "$wasi\bin\llvm-ar.exe"
$env:CFLAGS_wasm32_wasip2 = "-ffile-prefix-map=$cargoSrc=/cargo-registry -fmacro-prefix-map=$cargoSrc=/cargo-registry -ffile-prefix-map=$repo=/nvf-src -fmacro-prefix-map=$repo=/nvf-src"
$env:RUSTFLAGS = "--remap-path-prefix=$cargoSrc=/cargo-registry --remap-path-prefix=$repo=/nvf-src"

cargo build --manifest-path crates/fnv-codemod/js-host/Cargo.toml --target wasm32-wasip2 --release --locked
Copy-Item target/wasm32-wasip2/release/nvforever_js_host.wasm crates/fnv-codemod/assets/js_host.wasm -Force
```

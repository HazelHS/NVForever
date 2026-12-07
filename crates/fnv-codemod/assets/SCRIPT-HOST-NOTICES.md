# Bundled Script Host Notices

NVForever ships two unified `wasm32-wasip2` script-host components serving both
`api = "0.1"` and `api = "0.2"` code mods:

- `luau_host.wasm`: built from [the Luau Script Host guest](../luau-host/) (`mlua 0.12.3`, `luau0-src 0.24.1+luau748`, `wit-bindgen 0.64.0`)
- `js_host.wasm`: built from [the QuickJS Script Host guest](../js-host/) (`rquickjs 0.15.0`, `rquickjs-sys 0.15.0`, `wit-bindgen 0.64.0`)

Each guest package's `Cargo.lock` pins its exact dependency tree. This file records
the third-party license notices for the libraries linked into the checked-in
`wasm32-wasip2` binaries.

The [Apache-2.0 text](../../nvforever-codemod/LICENSE-APACHE) accompanies the SDK.

## Luau (`luau0-src 0.24.1+luau748`, Roblox Corporation)

```text
MIT License

Copyright (c) 2019-2026 Roblox Corporation
Copyright (c) 1994-2019 Lua.org, PUC-Rio.

Permission is hereby granted, free of charge, to any person obtaining a copy of
this software and associated documentation files (the "Software"), to deal in
the Software without restriction, including without limitation the rights to
use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies
of the Software, and to permit persons to whom the Software is furnished to do
so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## mlua-0.12.3, mlua-sys-0.14.0

```text
MIT License

Copyright (c) 2019-2026 Aleksandr Orlenko
Copyright (c) 2017-2019 Catherine West

Permission is hereby granted, free of charge, to any person obtaining a copy of
this software and associated documentation files (the "Software"), to deal in
the Software without restriction, including without limitation the rights to
use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies
of the Software, and to permit persons to whom the Software is furnished to do
so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## QuickJS / quickjs-ng (`rquickjs-sys 0.15.0`)

```text
MIT License

Copyright (c) 2017-2021 Fabrice Bellard
Copyright (c) 2017-2021 Charlie Gordon
Copyright (c) 2023-2026 Ben Noordhuis and quickjs-ng contributors

Permission is hereby granted, free of charge, to any person obtaining a copy of
this software and associated documentation files (the "Software"), to deal in
the Software without restriction, including without limitation the rights to
use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies
of the Software, and to permit persons to whom the Software is furnished to do
so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## rquickjs-0.15.0, rquickjs-core-0.15.0, rquickjs-macro-0.15.0

```text
MIT License

Copyright (c) 2020-2026 K. <kayo@illumium.org> and Mees Delzenne

Permission is hereby granted, free of charge, to any person obtaining a copy of
this software and associated documentation files (the "Software"), to deal in
the Software without restriction, including without limitation the rights to
use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies
of the Software, and to permit persons to whom the Software is furnished to do
so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## wit-bindgen-0.64.0 and Supporting Rust Crates (`bitflags`, `bstr`, `cfg-if`, `either`, `hashbrown`, `memchr`, `num-traits`, `parking_lot`, `rustc-hash`, `smallvec`)

Licensed under MIT OR Apache-2.0 (see [Apache-2.0](../../nvforever-codemod/LICENSE-APACHE) and [MIT](../../nvforever-codemod/LICENSE-MIT)).

## WASI SDK Runtime Libraries (`wasi-libc`, `libc++`, `libc++abi`, `libunwind` — WASI SDK 34.0)

`wasi-libc` is licensed under Apache-2.0 WITH LLVM-exception, Apache-2.0, MIT, and BSD-2-Clause (musl / CloudABI portions).
LLVM `libc++`, `libc++abi`, and `libunwind` are licensed under Apache-2.0 WITH LLVM-exception.

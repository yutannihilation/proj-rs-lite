# Web Build Notes: `wasm32-unknown-unknown`

An alternative to the Emscripten build described in [`web-build.md`](web-build.md).
The output is an ordinary `wasm-bindgen` package: the only thing the `.wasm`
imports is wasm-bindgen's own generated glue, so no `env` /
`wasi_snapshot_preview1` shim modules and no import map are needed.

## Requirements

| Tool | Version used | Notes |
|---|---|---|
| Rust | 1.100 (stable) | `rustup target add wasm32-unknown-unknown` |
| wasi-sdk | 35 | 33 or later; that is when the sysroot started shipping an exception-enabled libc++ |
| wasm-bindgen CLI | 0.2.131 | Must equal the version pinned in `proj-lite-web/Cargo.toml` |
| sqlite3 CLI | any | PROJ generates `proj.db` at build time |
| wasm-opt | optional | Needs exnref exception support (binaryen 124 works) |

## Build

```bash
export WASI_SDK_PATH=/path/to/wasi-sdk
```

```bash
scripts/build-web-bindgen.sh
```

```bash
node web/bindgen/smoke.mjs
```

The package lands in `web/bindgen/pkg/`; serve `web/bindgen/` with any static
file server to try the demo page.

## How it works

`wasm32-unknown-unknown` has no libc and no C++ runtime, which is what sank
earlier attempts. Rather than hand-rolling a libc, the C/C++ side borrows
wasi-sdk's:

1. **Compile C/C++ for `wasm32-wasip1`.** PROJ (via the wasi-sdk CMake toolchain
   file, set up in `proj-lite-sys/build.rs`) and SQLite (via `CC_`/`CFLAGS_`
   environment variables read by cc-rs, set in the build script) are compiled
   against the wasi-sdk sysroot. PROJ needs no source patches.
2. **Link those objects into the Rust module.** Wasm object files are not tied
   to a target triple, so `rust-lld` links them into the
   `wasm32-unknown-unknown` cdylib together with `libc++`, `libc++abi`,
   `libunwind` and `libc` from the sysroot.
3. **Satisfy WASI in Rust.** wasi-libc refers to each syscall as an undefined
   symbol named `__imported_wasi_snapshot_preview1_<name>`. Defining those
   symbols (`proj-lite-sys/src/wasi_shim.rs`) resolves them at link time, so
   they never become imports. PROJ runs on embedded resources only, so every
   shim just reports "no such file / descriptor".
4. **Run static constructors once.** `proj_sys::init()` calls
   `__wasm_call_ctors` behind a `Once`. Referencing it explicitly also stops
   wasm-ld from wrapping every export in a constructor/destructor pair.

## Flags worth knowing about

- `-fwasm-exceptions -mllvm -wasm-use-legacy-eh=false` (PROJ): PROJ throws and
  catches C++ exceptions internally, e.g. for an unknown CRS code. wasi-sdk's
  prebuilt runtime uses the standardized exnref flavor, so PROJ must too.
- `-DSQLITE_TEMP_STORE=3` (SQLite): keeps temp tables and sorters in memory.
  Without it, queries that spill to a temp file fail with `disk I/O error`;
  PROJ's lookup of a CRS by name is one of them.
- `-D_WASI_EMULATED_*`: opt in to wasi-libc's emulation of `mmap`, `getpid`,
  signals and process clocks, which SQLite and PROJ reference.
- `link-cplusplus` is built with its `libc++` feature on this target; its
  default probes for `-lstdc++`, which does not exist here.

## Runtime requirements

The module contains standard WebAssembly exception handling instructions
(`try_table` / `exnref`), so it needs an engine that implements them: current
Chrome, Firefox and Safari do. wasm-bindgen documents Node.js 22.22.3 as the
minimum for this; the build was tested with Node.js 22.24 and Chromium 159.

## Known limitations

- stdout/stderr are discarded, so PROJ's log lines are not visible.
- `clock_time_get` always reports 0 (no clock without a JS import).
- No filesystem and no network: only the embedded `proj.db` is available, as
  in the Emscripten build. Grid-based transformations are unavailable.
- Single-threaded only.
- The `__imported_wasi_snapshot_preview1_*` shims show up as (unused) wasm
  exports because Rust exports every `#[no_mangle]` symbol from a cdylib.
- Only release builds have been exercised.

## Size

With PROJ 9.8.1: 15.5 MB as linked, 13.4 MB after `wasm-opt -Oz`, about
3.4 MB gzipped. Roughly 10 MB of that is the embedded `proj.db`.

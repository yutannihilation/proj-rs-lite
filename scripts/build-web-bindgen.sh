#!/usr/bin/env bash
# Build proj-lite-web for wasm32-unknown-unknown and run wasm-bindgen on it.
#
# Requirements:
#   - WASI_SDK_PATH pointing at wasi-sdk 33 or later (exception-enabled libc++)
#   - rustup target wasm32-unknown-unknown
#   - wasm-bindgen CLI matching the wasm-bindgen version in Cargo.lock
#   - sqlite3 CLI (PROJ generates proj.db at build time)
#
# Usage: scripts/build-web-bindgen.sh [out-dir]   (default: web/bindgen/pkg)
set -euo pipefail

: "${WASI_SDK_PATH:?set WASI_SDK_PATH to a wasi-sdk (>= 33) installation}"

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT_DIR="${1:-${ROOT}/web/bindgen/pkg}"
SYSROOT="${WASI_SDK_PATH}/share/wasi-sysroot"

# cc-rs based dependencies (libsqlite3-sys) know nothing about a libc for
# wasm32-unknown-unknown, so point them at wasi-sdk's clang and sysroot. The
# trailing --target overrides the wasm32-unknown-unknown one cc-rs passes.
# SQLITE_TEMP_STORE=3 keeps SQLite's temp tables and sorters in memory: there is
# no filesystem, so anything spilling to a temp file fails with "disk I/O error"
# (PROJ's lookup of a CRS by name does this).
# PROJ itself is configured by proj-lite-sys/build.rs from WASI_SDK_PATH.
export CC_wasm32_unknown_unknown="${WASI_SDK_PATH}/bin/clang"
export AR_wasm32_unknown_unknown="${WASI_SDK_PATH}/bin/llvm-ar"
export CFLAGS_wasm32_unknown_unknown="--target=wasm32-wasip1 --sysroot=${SYSROOT} \
-D_WASI_EMULATED_MMAN -D_WASI_EMULATED_GETPID -D_WASI_EMULATED_SIGNAL -D_WASI_EMULATED_PROCESS_CLOCKS \
-USQLITE_THREADSAFE -DSQLITE_THREADSAFE=0 -DLONGDOUBLE_TYPE=double -DSQLITE_TEMP_STORE=3"

cd "${ROOT}"
cargo build --release --target wasm32-unknown-unknown -p proj-lite-web

rm -rf "${OUT_DIR}"
wasm-bindgen \
  --target web \
  --out-dir "${OUT_DIR}" \
  target/wasm32-unknown-unknown/release/proj_lite_web.wasm

# Optional size pass; needs a binaryen recent enough for exnref exceptions.
if command -v wasm-opt >/dev/null 2>&1; then
  wasm-opt -Oz --all-features \
    "${OUT_DIR}/proj_lite_web_bg.wasm" -o "${OUT_DIR}/proj_lite_web_bg.wasm"
fi

ls -l "${OUT_DIR}"

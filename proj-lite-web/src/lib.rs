//! Browser entry points.
//!
//! - `wasm32-unknown-unknown`: a `wasm-bindgen` API (see [`bindgen`]).
//! - `wasm32-unknown-emscripten`: raw C ABI exports called from hand-written JS.

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod bindgen;

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod raw;

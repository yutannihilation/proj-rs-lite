// Node smoke test for the wasm32-unknown-unknown + wasm-bindgen build.
// Usage: node web/bindgen/smoke.mjs [pkg-dir]   (default: ./pkg next to this file)
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const pkgDir = resolve(process.argv[2] ?? new URL("./pkg", import.meta.url).pathname);
const wasmBytes = await readFile(resolve(pkgDir, "proj_lite_web_bg.wasm"));
const mod = await import(pathToFileURL(resolve(pkgDir, "proj_lite_web.js")));

// The whole point of this target: nothing but wasm-bindgen's own glue is imported.
const importModules = new Set(
  WebAssembly.Module.imports(new WebAssembly.Module(wasmBytes)).map((i) => i.module),
);
for (const m of importModules) {
  assert.ok(!["env", "wasi_snapshot_preview1"].includes(m), `unexpected import module: ${m}`);
}

await mod.default({ module_or_path: wasmBytes });

const close = (actual, expected, tolerance) =>
  assert.ok(
    Math.abs(actual - expected) <= tolerance,
    `expected ${expected} (+/- ${tolerance}), got ${actual}`,
  );

// Reference values come from the native build of the same PROJ version.
const cases = [
  ["EPSG:2230", "EPSG:26946", [4760096.421921, 3744293.729449], [1450880.2910605022, 1141263.0111604782], 1e-6],
  ["EPSG:4326", "EPSG:3857", [139.7671, 35.6812], [15558802.401652545, 4256843.186542427], 1e-6],
  ["EPSG:4326", "EPSG:6677", [139.7671, 35.6812], [-5995.185165946433, -35367.230132542936], 1e-6],
  // Datum shift, exercising the operation search in proj.db.
  ["EPSG:4301", "EPSG:6668", [139.7671, 35.6812], [139.7638660290314, 35.684438884001736], 1e-11],
  ["EPSG:27700", "EPSG:4326", [530000, 180000], [-0.12835394047946935, 51.50399082763378], 1e-11],
  ["+proj=longlat +datum=WGS84", "+proj=utm +zone=54 +datum=WGS84", [139.7671, 35.6812], [388433.37462102075, 3949290.013536497], 1e-6],
  // Lookup by name: makes SQLite sort a large UNION, which needs temp storage.
  ["WGS 84", "WGS 84 / Pseudo-Mercator", [139.7671, 35.6812], [15558802.401652545, 4256843.186542427], 1e-6],
];
for (const [from, to, [x, y], [ex, ey], tolerance] of cases) {
  const [ox, oy] = mod.transform2_known_crs(from, to, x, y);
  close(ox, ex, tolerance);
  close(oy, ey, tolerance);
}

// PROJ reports these by throwing and catching C++ exceptions internally, so
// they must come back as ordinary JS errors and leave the module usable.
const failures = [
  ["EPSG:999999", /Unknown error \(code 4096\)/],
  ["not a crs", /Invalid PROJ string syntax/],
  ["", /Invalid PROJ string syntax/],
];
for (const [from, message] of failures) {
  assert.throws(() => mod.transform2_known_crs(from, "EPSG:4326", 0, 0), message);
}

// Rust's allocator and wasi-libc's malloc share one linear memory; churn both.
for (let i = 0; i < 300; i++) {
  const t = new mod.Transformer("EPSG:4326", i % 2 ? "EPSG:3857" : "EPSG:6677");
  const coords = new Float64Array(20000).map((_, j) => (j % 2 ? 35 + (j % 7) : 139 + (j % 5)));
  t.transform2_batch(coords);
  assert.ok(coords.every(Number.isFinite));
  t.free();
}
const big = new Float64Array(2_000_000).map((_, j) => (j % 2 ? 35.6812 : 139.7671));
const t = new mod.Transformer("EPSG:4326", "EPSG:3857");
t.transform2_batch(big);
close(big[big.length - 2], 15558802.401652545, 1e-6);
close(big[big.length - 1], 4256843.186542427, 1e-6);
t.free();

console.log(`ok (${(wasmBytes.length / 1e6).toFixed(1)} MB wasm, imports: ${[...importModules].join(", ")})`);

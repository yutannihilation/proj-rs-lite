// wasm-bindgen output for wasm32-unknown-unknown: the generated module is the
// only import the wasm needs, so no import map or env/WASI shims are involved.
import init, { transform2_known_crs } from "./pkg/proj_lite_web.js";

const resultEl = document.getElementById("result");
const runBtn = document.getElementById("run");

await init();

runBtn.addEventListener("click", () => {
  const from = document.getElementById("from").value;
  const to = document.getElementById("to").value;
  const x = Number(document.getElementById("x").value);
  const y = Number(document.getElementById("y").value);

  try {
    const [outX, outY] = transform2_known_crs(from, to, x, y);
    resultEl.textContent = JSON.stringify({ input: [x, y], output: [outX, outY] }, null, 2);
  } catch (err) {
    resultEl.textContent = `Error: ${err.message ?? err}`;
  }
});

resultEl.textContent = "Ready (wasm loaded).";

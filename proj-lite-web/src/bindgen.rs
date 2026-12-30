use proj_lite::Proj;
use wasm_bindgen::prelude::*;

/// A reusable CRS-to-CRS transformation.
#[wasm_bindgen]
pub struct Transformer {
    inner: Proj,
}

#[wasm_bindgen]
impl Transformer {
    /// Build a transformation between two CRS identifiers such as `EPSG:4326`.
    #[wasm_bindgen(constructor)]
    pub fn new(from: &str, to: &str) -> Result<Transformer, JsError> {
        let inner = Proj::new_known_crs(from, to)?;
        Ok(Transformer { inner })
    }

    /// Transform one point and return `[x, y]`.
    pub fn transform2(&self, x: f64, y: f64) -> Result<Vec<f64>, JsError> {
        let (x, y) = self.inner.transform2((x, y))?;
        Ok(vec![x, y])
    }

    /// Transform interleaved `[x0, y0, x1, y1, ...]` coordinates in place.
    pub fn transform2_batch(&self, coords: &mut [f64]) -> Result<(), JsError> {
        if coords.len() % 2 != 0 {
            return Err(JsError::new("coords must hold an even number of values"));
        }
        let (mut xs, mut ys): (Vec<f64>, Vec<f64>) =
            coords.chunks_exact(2).map(|c| (c[0], c[1])).unzip();
        self.inner.transform_batch2(&mut xs, &mut ys)?;
        for (c, (x, y)) in coords.chunks_exact_mut(2).zip(xs.into_iter().zip(ys)) {
            c[0] = x;
            c[1] = y;
        }
        Ok(())
    }
}

/// One-shot convenience wrapper around [`Transformer`].
#[wasm_bindgen]
pub fn transform2_known_crs(from: &str, to: &str, x: f64, y: f64) -> Result<Vec<f64>, JsError> {
    Transformer::new(from, to)?.transform2(x, y)
}

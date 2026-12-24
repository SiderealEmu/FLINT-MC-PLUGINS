//! Density functions as a data pack writes them, put together in Rust.

use serde_json::{Value, json};

pub fn add(a: impl Into<Value>, b: impl Into<Value>) -> Value {
    two("add", a, b)
}

pub fn mul(a: impl Into<Value>, b: impl Into<Value>) -> Value {
    two("mul", a, b)
}

pub fn min(a: impl Into<Value>, b: impl Into<Value>) -> Value {
    two("min", a, b)
}

pub fn max(a: impl Into<Value>, b: impl Into<Value>) -> Value {
    two("max", a, b)
}

fn two(ty: &str, a: impl Into<Value>, b: impl Into<Value>) -> Value {
    json!({"type": format!("minecraft:{ty}"), "left": a.into(), "right": b.into()})
}

pub fn abs(a: impl Into<Value>) -> Value {
    json!({"type": "minecraft:abs", "input": a.into()})
}

pub fn square(a: impl Into<Value>) -> Value {
    json!({"type": "minecraft:square", "input": a.into()})
}

/// Work it out once for each place (a column, for what does not change with height).
pub fn cache(a: impl Into<Value>) -> Value {
    json!({"type": "minecraft:cache", "input": a.into()})
}

/// `first` where `alpha` is 0, `second` where it is 1.
pub fn lerp(alpha: impl Into<Value>, first: impl Into<Value>, second: impl Into<Value>) -> Value {
    json!({"type": "minecraft:lerp", "alpha": alpha.into(), "first": first.into(), "second": second.into()})
}

/// `then` where `of` is from `from` up to (not at) `to`, `other` elsewhere. Where nothing of a
/// chunk is in that range the server never works `then` out, which is what this is for.
pub fn within(of: impl Into<Value>, from: f64, to: f64, then: impl Into<Value>, other: impl Into<Value>) -> Value {
    json!({"type": "minecraft:range_choice", "input": of.into(), "min_inclusive": from, "max_exclusive": to, "when_in_range": then.into(), "when_out_of_range": other.into()})
}

/// `f(at)` where `at`, which is never below 0, is not 0. It has to be 0 where `at` is.
pub fn only_at(at: Value, f: impl FnOnce(Value) -> Value) -> Value {
    let at = cache(at);
    within(at.clone(), f32::MIN_POSITIVE as f64, 1e6, f(at), 0.0)
}

/// A noise that is the same at every height. `scale`: noise units per block.
pub fn flat_noise(id: &str, scale: f64) -> Value {
    json!({"type": "minecraft:noise", "noise": id, "xz_scale": scale, "y_scale": 0.0, "shift_x": "minecraft:shift_x", "shift_z": "minecraft:shift_z"})
}

pub fn noise(id: &str, xz: f64, y: f64) -> Value {
    json!({"type": "minecraft:noise", "noise": id, "xz_scale": xz, "y_scale": y})
}

/// Rises (or falls) with height between two heights, and stays level beyond them.
pub fn by_height(from: (i32, f64), to: (i32, f64)) -> Value {
    json!({"type": "minecraft:gradient", "axis": "y", "from_coordinate": from.0, "from_value": from.1, "to_coordinate": to.0, "to_value": to.1})
}

/// How far a column is from the middle of the world.
pub fn from_origin() -> Value {
    json!({"type": "minecraft:slice", "axis": "y", "coordinate": 0, "input": {"type": "minecraft:distance_to_point", "point": [0, 0, 0], "metric": "euclidean"}})
}

/// Work it out on every fourth block and draw straight lines between.
pub fn coarse(a: impl Into<Value>) -> Value {
    let cell = |n: i32| json!({"cell_size": n, "mode": "interpolate_linear"});
    json!({"type": "minecraft:upscale", "input": a.into(), "x": cell(4), "y": cell(4), "z": cell(4)})
}

/// A noise file: `octaves` layers, the widest `2^-base` units wide, each half as strong as
/// the one before times its number in `strengths`.
pub fn noise_file(base: i32, strengths: &[f64]) -> Value {
    json!({"base_octave": base, "octave_count": strengths.len(), "amplitude_modifiers": strengths, "base_amplitude": 1.0})
}

/// A curve through points (where, how much): smooth, level beyond both ends, and never
/// above or below the two points it runs between.
pub fn curve(of: impl Into<Value>, points: &[(f64, f64)]) -> Value {
    let points: Vec<(f64, Value)> = points.iter().map(|&(x, y)| (x, Value::from(y))).collect();
    curves(of, &points)
}

/// `curve`, where each point's value may be a curve of its own (made by this function).
/// Those are joined with level ends.
pub fn curves(of: impl Into<Value>, points: &[(f64, Value)]) -> Value {
    json!({"type": "minecraft:spline", "spline": spline(of, points)})
}

/// The inside of `curves`, for a curve in a curve.
pub fn spline(of: impl Into<Value>, points: &[(f64, Value)]) -> Value {
    let nums: Option<Vec<f64>> = points.iter().map(|(_, v)| v.as_f64()).collect();
    let slopes = match nums {
        Some(y) => slopes(&points.iter().map(|p| p.0).collect::<Vec<_>>(), &y),
        None => vec![0.0; points.len()],
    };
    let points: Vec<Value> = points.iter().zip(slopes).map(|((x, v), d)| json!({"location": x, "value": v, "derivative": d})).collect();
    json!({"coordinate": of.into(), "points": points})
}

/// `spline` through plain numbers.
pub fn line(of: impl Into<Value>, points: &[(f64, f64)]) -> Value {
    spline(of, &points.iter().map(|&(x, y)| (x, Value::from(y))).collect::<Vec<_>>())
}

/// Slopes that keep a cubic curve between its points (Fritsch and Butland): level at the
/// ends and wherever it turns.
fn slopes(x: &[f64], y: &[f64]) -> Vec<f64> {
    let mut out = vec![0.0; x.len()];
    for i in 1..x.len().saturating_sub(1) {
        let (h0, h1) = (x[i] - x[i - 1], x[i + 1] - x[i]);
        let (d0, d1) = ((y[i] - y[i - 1]) / h0, (y[i + 1] - y[i]) / h1);
        if d0 * d1 > 0.0 {
            let (w0, w1) = (2.0 * h1 + h0, h1 + 2.0 * h0);
            out[i] = (w0 + w1) / (w0 / d0 + w1 / d1);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Between two points a curve stays between their values.
    #[test]
    fn curves_do_not_overshoot() {
        let p = [(-1.0, 0.0), (-0.9, 0.1), (0.0, 0.11), (0.05, 0.9), (0.3, 0.9), (1.0, 0.2)];
        let (x, y): (Vec<f64>, Vec<f64>) = p.iter().copied().unzip();
        let d = slopes(&x, &y);
        assert_eq!((d[0], d[4], d[5]), (0.0, 0.0, 0.0));
        for i in 0..x.len() - 1 {
            let h = x[i + 1] - x[i];
            for k in 0..=50 {
                let t = k as f64 / 50.0;
                let (t2, t3) = (t * t, t * t * t);
                let v = (2.0 * t3 - 3.0 * t2 + 1.0) * y[i] + (t3 - 2.0 * t2 + t) * h * d[i] + (3.0 * t2 - 2.0 * t3) * y[i + 1] + (t3 - t2) * h * d[i + 1];
                let (lo, hi) = (y[i].min(y[i + 1]), y[i].max(y[i + 1]));
                assert!(v >= lo - 1e-9 && v <= hi + 1e-9, "{v} between {lo} and {hi}");
            }
        }
    }
}

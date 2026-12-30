//! Partial camera registration from corresponding, manually marked points.
//! Fit a similarity transform (uniform scale, roll and translation) without reflection.
use serde::Serialize;
use std::collections::BTreeMap;
pub type Points = BTreeMap<String, [f64; 2]>;

#[derive(Serialize)]
pub struct Fit {
    pub shared: Vec<String>,
    pub scale: f64,
    pub roll_degrees: f64,
    pub translation: [f64; 2],
    pub rms_frame_width: f64,
}

pub fn align(a: &Points, b: &Points) -> Option<Fit> {
    let shared: Vec<_> = a.keys().filter(|k| b.contains_key(*k)).cloned().collect();
    let n = shared.len() as f64;
    if n < 3. {
        return None;
    }
    let centre = |points: &Points| {
        let mut c = [0., 0.];
        for k in &shared {
            c[0] += points[k][0] / n;
            c[1] += points[k][1] / n
        }
        c
    };
    let (ca, cb) = (centre(a), centre(b));
    let mut dot = 0.;
    let mut cross = 0.;
    let mut norm = 0.;
    for k in &shared {
        let [x, y] = a[k];
        let [u, v] = b[k];
        let (x, y, u, v) = (x - ca[0], y - ca[1], u - cb[0], v - cb[1]);
        dot += x * u + y * v;
        cross += x * v - y * u;
        norm += x * x + y * y;
    }
    if norm < 1e-10 || dot.hypot(cross) < 1e-10 {
        return None;
    }
    let (p, q) = (dot / norm, cross / norm);
    let tx = cb[0] - p * ca[0] + q * ca[1];
    let ty = cb[1] - q * ca[0] - p * ca[1];
    let error = shared
        .iter()
        .map(|k| {
            let [x, y] = a[k];
            let [u, v] = b[k];
            (p * x - q * y + tx - u).powi(2) + (q * x + p * y + ty - v).powi(2)
        })
        .sum::<f64>();
    Some(Fit {
        shared,
        scale: p.hypot(q),
        roll_degrees: q.atan2(p).to_degrees(),
        translation: [tx, ty],
        rms_frame_width: (error / n).sqrt(),
    })
}

#[test]
fn similarity_fit_recovers_roll() {
    let a = Points::from([
        ("a".into(), [0., 0.]),
        ("b".into(), [1., 0.]),
        ("c".into(), [0., 1.]),
    ]);
    let b = a
        .iter()
        .map(|(k, [x, y])| (k.clone(), [0.5 - 0.5 * y, 0.5 * x]))
        .collect();
    let f = align(&a, &b).unwrap();
    assert!((f.roll_degrees - 90.).abs() < 1e-8 && f.rms_frame_width < 1e-8);
    assert!(align(&a, &Points::new()).is_none());
}

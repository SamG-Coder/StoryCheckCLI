//! Midranks avoid assuming a shared metric depth scale or breaking pixel ties.
use image::{ImageBuffer, Luma, Rgb, RgbImage};
use serde::Serialize;

pub type Depth = ImageBuffer<Luma<u16>, Vec<u16>>;

struct Ranks {
    lookup: Vec<f64>,
    count: usize,
}

impl Ranks {
    fn new(samples: impl Iterator<Item = u16>) -> Self {
        let mut lookup = vec![0.; 65536];
        let mut count = 0;
        for value in samples {
            lookup[value as usize] += 1.;
            count += 1;
        }
        let mut prefix = 0.;
        for bin in &mut lookup {
            let n = *bin;
            *bin = (prefix + 0.5 * n) / (count.max(1) as f64);
            prefix += n;
        }
        Self { lookup, count }
    }
}

#[derive(Serialize)]
pub struct MapScore {
    pub pixels: usize,
    pub fraction: f64,
    pub spearman: Option<f64>,
    pub vertical_baseline: Option<f64>,
    pub mean_rank_gap: Option<f64>,
}

// Pixel agreement is conditional on Stage B coverage. Never include its inferred floor.
pub fn compare(expected: &Depth, observed: &Depth, mask: &[u8]) -> (MapScore, RgbImage) {
    assert_eq!(expected.dimensions(), observed.dimensions());
    assert_eq!(mask.len(), expected.as_raw().len());
    let valid = || {
        expected
            .as_raw()
            .iter()
            .zip(observed.as_raw())
            .zip(mask)
            .filter_map(|((&a, &b), &m)| (a != 0 && b != 0 && m >= 144).then_some((a, b)))
    };
    let a = Ranks::new(valid().map(|(x, _)| x));
    let b = Ranks::new(valid().map(|(_, y)| y));
    let (mut aa, mut bb, mut ab, mut gap) = (0., 0., 0., 0.);
    // Rank image rows on exactly the same support as the projected depth.
    let width = expected.width() as usize;
    let mut row_counts = vec![0usize; expected.height() as usize];
    for (i, ((&x, &y), &m)) in expected
        .as_raw()
        .iter()
        .zip(observed.as_raw())
        .zip(mask)
        .enumerate()
    {
        if x != 0 && y != 0 && m >= 144 {
            row_counts[i / width] += 1
        }
    }
    let mut prefix = 0;
    let rows: Vec<_> = row_counts
        .iter()
        .map(|&n| {
            let rank = (prefix as f64 + 0.5 * n as f64) / (a.count.max(1) as f64) - 0.5;
            prefix += n;
            rank
        })
        .collect();
    let (mut yy, mut yb) = (0., 0.);
    let mut diff = RgbImage::from_pixel(expected.width(), expected.height(), Rgb([22, 30, 38]));
    for (i, (((&x, &y), &m), pix)) in expected
        .as_raw()
        .iter()
        .zip(observed.as_raw())
        .zip(mask)
        .zip(diff.pixels_mut())
        .enumerate()
    {
        if x == 0 || y == 0 || m < 144 {
            continue;
        }
        let u = a.lookup[x as usize] - 0.5;
        let v = b.lookup[y as usize] - 0.5;
        aa += u * u;
        bb += v * v;
        ab += u * v;
        let row = rows[i / width];
        yy += row * row;
        yb += row * v;
        let delta = v - u;
        gap += delta.abs();
        let t = (delta.abs() * 2.).min(1.);
        let end = if delta > 0. {
            [241., 92., 40.]
        } else {
            [41., 116., 239.]
        };
        *pix = Rgb(end.map(|c| (223. + (c - 223.) * t) as u8));
    }
    let score = MapScore {
        pixels: a.count,
        fraction: a.count as f64 / mask.len() as f64,
        spearman: (aa > 0. && bb > 0.).then(|| (ab / (aa * bb).sqrt()).clamp(-1., 1.)),
        vertical_baseline: (yy > 0. && bb > 0.).then(|| (yb / (yy * bb).sqrt()).clamp(-1., 1.)),
        mean_rank_gap: (a.count > 0).then(|| gap / a.count as f64),
    };
    (score, diff)
}

/// Median in a 5×5 neighbourhood of a manually reviewed point, on the native grid.
pub fn sample(map: &Depth, [x, y]: [f64; 2]) -> Option<f64> {
    let (w, h) = map.dimensions();
    let cx = (x * (w - 1) as f64).round() as u32;
    let cy = (y * (h - 1) as f64).round() as u32;
    let mut patch = Vec::with_capacity(25);
    for j in cy.saturating_sub(2)..=(cy + 2).min(h - 1) {
        for i in cx.saturating_sub(2)..=(cx + 2).min(w - 1) {
            let v = map.get_pixel(i, j)[0];
            if v > 0 {
                patch.push(v)
            }
        }
    }
    patch.sort_unstable();
    patch.get(patch.len() / 2).map(|&v| v as f64 / 65535.)
}

#[test]
fn ties_masks_and_inversion() {
    let map = |v| Depth::from_raw(5, 1, v).unwrap();
    let a = map(vec![10, 10, 50, 100, 0]);
    let mask = [224, 144, 224, 64, 224];
    let (same, _) = compare(&a, &map(vec![2, 2, 3, 1, 1]), &mask);
    assert_eq!(same.pixels, 3);
    assert_eq!(same.spearman, Some(1.));
    assert_eq!(same.mean_rank_gap, Some(0.));
    assert!(same.vertical_baseline.is_none());
    let gradient = Depth::from_raw(2, 2, vec![1, 1, 2, 2]).unwrap();
    assert_eq!(
        compare(&gradient, &gradient, &[255; 4]).0.vertical_baseline,
        Some(1.)
    );
    assert_eq!(
        compare(&a, &map(vec![100, 100, 2, 3, 4]), &mask).0.spearman,
        Some(-1.)
    );
    assert!(compare(&a, &map(vec![1; 5]), &mask).0.spearman.is_none());
    assert_eq!(compare(&a, &a, &[0; 5]).0.pixels, 0);
}

#[test]
fn patch_sampling_ignores_holes_and_clips_boundaries() {
    let map = Depth::from_raw(3, 1, vec![0, 100, 100]).unwrap();
    assert_eq!(sample(&map, [1., 0.]), Some(100. / 65535.));
    assert_eq!(sample(&Depth::new(1, 1), [0., 0.]), None);
}

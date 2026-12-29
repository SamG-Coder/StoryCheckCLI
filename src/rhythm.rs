use serde::Serialize;
use std::f64::consts::TAU;

#[derive(Serialize)]
pub struct Sentence {
    pub line: usize,
    pub text: String,
    pub words: usize,
    pub parts: usize,
    pub third: usize,
}

pub fn sentences(line: usize, prose: &str) -> impl Iterator<Item = Sentence> + '_ {
    prose
        .split_inclusive(['.', '?', '!'])
        .map(str::trim)
        .filter(|s| s.chars().any(char::is_alphanumeric))
        .map(move |s| Sentence {
            line,
            text: s.to_owned(),
            third: 0,
            words: s
                .split_whitespace()
                .filter(|w| w.chars().any(char::is_alphanumeric))
                .count(),
            parts: s
                .split([',', ';', '—'])
                .filter(|p| p.chars().any(char::is_alphanumeric))
                .count(),
        })
}

#[derive(Serialize)]
pub struct Rhythm {
    pub means: [Option<f64>; 3],
    pub cycles: Vec<f64>,
    pub triples: usize,
}

pub fn analyze(rows: &mut [Sentence]) -> Rhythm {
    let n = rows.len();
    let mut sums = [0; 3];
    let mut counts = [0; 3];
    for (i, row) in rows.iter_mut().enumerate() {
        row.third = i * 3 / n;
        sums[row.third] += row.words;
        counts[row.third] += 1;
    }
    let means = std::array::from_fn(|i| (counts[i] > 0).then(|| sums[i] as f64 / counts[i] as f64));
    let lengths: Vec<_> = rows.iter().map(|r| r.words as f64).collect();
    Rhythm {
        means,
        cycles: spectrum(&lengths),
        triples: rows.iter().filter(|r| r.parts == 3).count(),
    }
}

// Project the centered signal onto both phases. Require four samples per cycle.
fn spectrum(values: &[f64]) -> Vec<f64> {
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    let energy = values.iter().map(|x| (x - mean).powi(2)).sum::<f64>();
    (1..=6.min(values.len() / 4))
        .map(|k| {
            if energy == 0.0 {
                return 0.0;
            }
            let (mut sin, mut cos) = (0., 0.);
            for (i, x) in values.iter().enumerate() {
                let phase = TAU * k as f64 * i as f64 / n;
                sin += (x - mean) * phase.sin();
                cos += (x - mean) * phase.cos();
            }
            (2. * (sin * sin + cos * cos) / (n * energy)).min(1.)
        })
        .collect()
}

#[test]
fn separates_three_cycles_from_one_and_flat() {
    let wave: Vec<_> = (0..48)
        .map(|i| 10. + (TAU * 3. * i as f64 / 48. + 0.7).cos())
        .collect();
    assert!(spectrum(&wave)[2] > 0.9999);
    assert!(spectrum(&wave)[0] < 1e-9);
    assert_eq!(spectrum(&[4.; 12])[2], 0.);
    assert_eq!(spectrum(&[1.; 11]).len(), 2);
}

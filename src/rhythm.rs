use serde::Serialize;
use std::f64::consts::TAU;

#[derive(Serialize)]
pub struct Sentence {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub depth: Vec<crate::depth::Cue>,
    pub line: usize,
    pub text: String,
    pub words: usize,
    pub parts: usize,
    pub third: usize,
}

/// Parse one paragraph while retaining the physical line where each sentence starts.
pub fn sentences(mut line: usize, prose: &str) -> Vec<Sentence> {
    let mut rows = Vec::new();
    let mut start = 0;
    let mut chars = prose.char_indices().peekable();
    while let Some((i, ch)) = chars.next() {
        if !matches!(ch, '.' | '?' | '!') {
            continue;
        }
        let mut end = i + 1;
        let next = &prose[end..];
        if ch == '.' {
            let title = prose[start..i]
                .rsplit(|c: char| !c.is_alphabetic())
                .next()
                .unwrap_or("");
            if !next.trim().is_empty()
                && matches!(
                    title,
                    "Mr" | "Mrs"
                        | "Ms"
                        | "Dr"
                        | "Prof"
                        | "St"
                        | "Rev"
                        | "Capt"
                        | "Col"
                        | "Gen"
                        | "Lt"
                )
            {
                continue;
            }
            if next.starts_with(|c: char| c.is_ascii_digit())
                && prose[..i].ends_with(|c: char| c.is_ascii_digit())
            {
                continue;
            }
        }
        // Keep terminal punctuation and closing quotation marks with the speaker.
        while let Some(&(offset, c)) = chars.peek() {
            if !matches!(c, '.' | '!' | '?' | '”' | '’' | '"' | ')' | ']') {
                break;
            }
            end = offset + c.len_utf8();
            chars.next();
        }
        append_sentence(&mut rows, &mut line, &prose[start..end]);
        start = end;
    }
    append_sentence(&mut rows, &mut line, &prose[start..]);
    rows
}

fn append_sentence(rows: &mut Vec<Sentence>, line: &mut usize, raw: &str) {
    let trimmed = raw.trim_start();
    let first = *line + raw[..raw.len() - trimmed.len()].matches('\n').count();
    *line += raw.matches('\n').count();
    let text = trimmed.split_whitespace().collect::<Vec<_>>().join(" ");
    let words = text
        .split_whitespace()
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .count();
    if words == 0 {
        return;
    }
    let parts = text
        .split([',', ';', '—'])
        .filter(|p| p.chars().any(char::is_alphanumeric))
        .count();
    rows.push(Sentence {
        depth: crate::depth::extract(&text),
        line: first,
        text,
        words,
        parts,
        third: 0,
    });
}
#[derive(Serialize)]
pub struct Rhythm {
    pub means: [Option<f64>; 3],
    pub cycles: Vec<f64>,
    /// Three-cycle fit for each consecutive 15-sentence passage, in reading order.
    pub windows_15: Vec<f64>,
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
        windows_15: lengths
            .windows(15)
            .map(|window| spectrum(window)[2])
            .collect(),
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

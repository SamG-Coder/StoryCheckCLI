//! Bounded-width, dependency-free SVG maps. Each row covers one scene.
use crate::{Report, depth::Layer};
use std::{fmt::Write, fs, io, path::Path};

const WIDTH: usize = 1200;
const LEFT: usize = 210;
const PLOT: usize = 960;
const BINS: usize = 48;
const HEAT: [&str; 6] = [
    "#e4f1ed", "#b6e2d8", "#76c9be", "#369991", "#166466", "#093e46",
];
const LAYERS: [(Layer, &str, &str); 4] = [
    (Layer::Near, "Near", "#da6631"),
    (Layer::Middle, "Middle", "#d8a230"),
    (Layer::Far, "Far", "#356aaa"),
    (Layer::Relative, "Relative", "#785998"),
];

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub fn write_maps(report: &Report, dir: &Path) -> io::Result<()> {
    fs::write(dir.join("heatmap.svg"), render(report, false))?;
    fs::write(dir.join("depth.svg"), render(report, true))
}

fn render(report: &Report, depth: bool) -> String {
    let step = if depth { 48 } else { 29 };
    let height = 170 + step * report.scenes.len();
    let (title, caption) = if depth {
        (
            "Depth cues",
            "Bands run from near to far, then relative. Grey means no explicit cue. Hover for phrases.",
        )
    } else {
        (
            "Sentence length",
            "Mean words per sentence across each scene, left to right. Hover for sentence ranges.",
        )
    };
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{height}" viewBox="0 0 {WIDTH} {height}">
    <rect width="100%" height="100%" fill="#faf9f5"/>
    <g font-family="Segoe UI, sans-serif" font-size="14" fill="#15393a">
    <text x="30" y="31" font-size="13" letter-spacing="2">STORYCHECKCLI   /   {}</text>
    <text x="30" y="70" font-weight="700" font-size="29">{title}</text>
    <text x="30" y="97">{caption}</text>"##,
        escape(&report.world.title.chars().take(80).collect::<String>())
    );
    if depth {
        for (i, (_, label, color)) in LAYERS.iter().enumerate() {
            legend(&mut svg, i, label, color);
        }
    } else {
        for (i, label) in ["1–5", "6–10", "11–15", "16–20", "21–25", "26+"]
            .iter()
            .enumerate()
        {
            legend(&mut svg, i, label, HEAT[i]);
        }
    }
    for (index, scene) in report.scenes.iter().enumerate() {
        let y = 148 + index * step;
        let n = scene.rows.len();
        let count = n.min(BINS);
        let label = escape(&scene.name.chars().take(21).collect::<String>());
        write!(
            svg,
            r#"<text x="30" y="{}">{label}</text>"#,
            y + step / 2 + 3
        )
        .unwrap();
        for bin in 0..count {
            let start = bin * n / count;
            let end = (bin + 1) * n / count;
            let rows = &scene.rows[start..end];
            let x = LEFT + bin * PLOT / count;
            let w = LEFT + (bin + 1) * PLOT / count - x - 2;
            let range = format!(
                "{} · sentences {}–{} · line {}",
                label,
                start + 1,
                end,
                rows[0].line
            );
            if depth {
                let mut flags = [false; 4];
                let mut notes = String::new();
                for (i, row) in rows.iter().enumerate() {
                    for cue in &row.depth {
                        for (j, (layer, _, _)) in LAYERS.iter().enumerate() {
                            if *layer == cue.layer {
                                flags[j] = true;
                            }
                        }
                        write!(notes, " · {}: {}", start + i + 1, escape(&cue.phrase)).unwrap();
                    }
                }
                write!(svg,r##"<g><title>{range}{notes}</title><rect x="{x}" y="{y}" width="{w}" height="40" fill="#e4e9e8"/>"##).unwrap();
                for (j, (_, _, color)) in LAYERS.iter().enumerate() {
                    if flags[j] {
                        write!(
                            svg,
                            r#"<rect x="{x}" y="{}" width="{w}" height="10" fill="{color}"/>"#,
                            y + j * 10
                        )
                        .unwrap();
                    }
                }
                svg.push_str("</g>");
            } else {
                let words: usize = rows.iter().map(|r| r.words).sum();
                let mean = words as f64 / rows.len() as f64;
                let color = HEAT[((words - 1) / (5 * rows.len())).min(5)];
                write!(svg,r#"<rect x="{x}" y="{y}" width="{w}" height="24" rx="2" fill="{color}"><title>{range} · {mean:.1} words</title></rect>"#).unwrap();
            }
        }
    }
    svg.push_str("</g></svg>");
    svg
}

fn legend(svg: &mut String, i: usize, label: &str, color: &str) {
    let x = LEFT + i * 135;
    write!(svg,r#"<rect x="{x}" y="116" width="18" height="14" rx="2" fill="{color}"/><text x="{}" y="128">{label}</text>"#,x+26).unwrap();
}

#[test]
fn maps_escape_titles_and_retain_multiple_depths() {
    let world = serde_json::from_str(r#"{"title":"A & B"}"#).unwrap();
    let report = crate::analyze(
        world,
        "# <View>\nNearby, hills on the horizon.",
        Default::default(),
    )
    .unwrap();
    for mode in [false, true] {
        let svg = render(&report, mode);
        assert!(svg.contains("A &amp; B") && svg.contains("&lt;View&gt;"));
        assert!(svg.contains("sentences 1–1"));
        if mode {
            assert!(svg.contains("1: Nearby") && svg.contains("1: on the horizon"));
        }
    }
}

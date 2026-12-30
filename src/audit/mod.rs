//! Page-level evidence. Keep machine observations separate from reviewer annotations.
mod geometry;
mod marks;
#[cfg(feature = "ort")]
pub mod segment;
use crate::Result;
use geometry::Points;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    story: String,
    pages: Vec<Page>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    frame: String,
    moment: String,
    note: String,
    #[serde(default)]
    counts: BTreeMap<String, [usize; 2]>,
    #[serde(default)]
    traits: BTreeMap<String, String>,
    #[serde(default)]
    points: Points,
    #[serde(default)]
    relations: Vec<[String; 3]>,
    #[serde(default)]
    align_to: Option<usize>,
    #[serde(default)]
    bands: Vec<[f64; 4]>,
}

fn relation(
    kind: &str,
    a: [f64; 2],
    b: [f64; 2],
    depth: &crate::compare::metrics::Depth,
) -> Result<&'static str> {
    let diff = match kind {
        "left" => b[0] - a[0],
        "above" => b[1] - a[1],
        "nearer" => match (
            crate::compare::metrics::sample(depth, a),
            crate::compare::metrics::sample(depth, b),
        ) {
            (Some(x), Some(y)) => x - y,
            _ => return Ok("unknown"),
        },
        _ => return Err(format!("Unknown relation {kind}").into()),
    };
    Ok(if diff.abs() < 0.01 {
        "uncertain"
    } else if diff > 0. {
        "agree"
    } else {
        "reversed"
    })
}

fn registered(p: &Page, aspect: f64) -> Points {
    p.points
        .iter()
        .map(|(name, [x, y])| (name.clone(), [*x, y / aspect]))
        .collect()
}

pub fn run(plan: &str, out: &str) -> Result<()> {
    let input: Plan = crate::read_json(plan)?;
    let base = Path::new(plan).parent().unwrap();
    let story = fs::read_to_string(base.join(&input.story))?;
    let pages: Vec<_> = story.split('\x0c').map(str::trim).collect();
    if pages.len() != input.pages.len() {
        return Err("Provide one review per form-feed separated page".into());
    }
    let dir = Path::new(out);
    fs::create_dir_all(dir)?;
    if dir.canonicalize()? == Path::new(plan).canonicalize()?.parent().unwrap() {
        return Err("Choose a separate report directory".into());
    }
    let mut records = Vec::new();
    let mut registered_pages = Vec::new();
    let mut first = BTreeMap::new();
    for (i, p) in input.pages.iter().enumerate() {
        let n = i + 1;
        let file = |ext: &str| base.join(format!("{}.{ext}", p.frame));
        let objects: Vec<Value> = serde_json::from_slice(&fs::read(file("objects.json"))?)?;
        let depth = image::open(file("depth.png"))?.into_luma16();
        let mask = image::open(file("mask.png"))?.into_luma8();
        let (w, h) = image::image_dimensions(file("png"))?;
        if p.points
            .values()
            .flatten()
            .any(|v| !(0.0..=1.0).contains(v))
        {
            return Err(format!("Invalid point on page {n}").into());
        }
        let mut counts = vec![];
        for (label, [lo, hi]) in &p.counts {
            if lo > hi {
                return Err("Inverted count range".into());
            }
            let found = objects.iter().filter(|o| o["label"] == *label).count();
            counts.push(json!({"label":label,"min":lo,"max":hi,"found":found,"ok":(*lo..=*hi).contains(&found)}))
        }
        let mut spatial = vec![];
        for [a, kind, b] in &p.relations {
            let point = |s: &str| {
                p.points
                    .get(s)
                    .copied()
                    .ok_or_else(|| format!("Missing landmark {s} on page {n}"))
            };
            let status = relation(kind, point(a)?, point(b)?, &depth)?;
            spatial.push(json!({"a":a,"kind":kind,"b":b,"status":status}));
        }
        let mut continuity = vec![];
        let mut traits = p.traits.clone();
        let mut strokes = vec![];
        if !p.bands.is_empty() {
            let l = p.points.get("screen L").ok_or("Missing screen L")?[0];
            let r = p.points.get("screen R").ok_or("Missing screen R")?[0];
            if l >= r {
                return Err("Invalid screen edges".into());
            }
            strokes = marks::find(&image::open(file("png"))?.into_luma8(), &p.bands)?;
            traits.insert("Stroke count".into(), strokes.len().to_string());
            if !strokes.is_empty() {
                let side = if strokes.iter().all(|v| v[0] < l) {
                    "left"
                } else if strokes.iter().all(|v| v[0] > r) {
                    "right"
                } else {
                    "mixed or inside"
                };
                traits.insert("Stroke side".into(), side.into());
            }
        }
        for (key, value) in &traits {
            if value.is_empty() {
                continue;
            }
            let (prior, reference) = first.entry(key.clone()).or_insert((n, value.clone()));
            if *prior != n {
                continuity.push(json!({"name":key,"prior":prior,"expected":reference,"observed":value,"ok":*reference==*value}));
            }
        }
        let current = registered(p, w as f64 / h as f64);
        let fit = if let Some(k) = p.align_to {
            if k == 0 || k >= n {
                return Err("Alignment needs an earlier page".into());
            }
            geometry::align(&registered_pages[k - 1], &current)
        } else {
            None
        };
        registered_pages.push(current);
        let mut labels = vec![vec![]; objects.len()];
        let (mw, mh) = mask.dimensions();
        for (x, y, id) in mask.enumerate_pixels() {
            if id[0] == 0 {
                continue;
            }
            let bucket = labels
                .get_mut(id[0] as usize - 1)
                .ok_or("Invalid mask ID")?;
            let v = depth.get_pixel(x * depth.width() / mw, y * depth.height() / mh)[0];
            if v != 0 {
                bucket.push(v)
            }
        }
        let proximity: Vec<_> = labels
            .iter_mut()
            .map(|v| {
                let mid = v.len() / 2;
                if v.is_empty() {
                    None
                } else {
                    Some(*v.select_nth_unstable(mid).1 as f64 / 65535.)
                }
            })
            .collect();
        for ext in ["png", "mask.png", "depth.png"] {
            fs::copy(file(ext), dir.join(format!("{n}.{ext}")))?;
        }
        image::RgbImage::from_fn(mw, mh, |x, y| {
            let id = mask.get_pixel(x, y)[0];
            image::Rgb([
                id.wrapping_mul(93),
                id.wrapping_mul(177),
                id.wrapping_mul(219),
            ])
        })
        .save(dir.join(format!("{n}.colors.png")))?;
        println!(
            "Page {n} · {} detections · {} count alerts · {} continuity differences",
            objects.len(),
            counts.iter().filter(|v| v["ok"] == false).count(),
            continuity.iter().filter(|v| v["ok"] == false).count()
        );
        records.push(json!({"page":n,"text":pages[i],"moment":p.moment,"note":p.note,"detections":objects,"proximity":proximity,"counts":counts,"spatial":spatial,"points":p.points,"traits":traits,"strokes":strokes,"bands":p.bands,"continuity":continuity,"fit":fit,"align_to":p.align_to}));
    }
    fs::write(dir.join("audit.json"), serde_json::to_vec_pretty(&records)?)?;
    let data = serde_json::to_string(&records)?.replace('<', "\\u003c");
    fs::write(
        dir.join("index.html"),
        include_str!("viewer.html").replace("__DATA__", &data),
    )?;
    Ok(())
}

#[test]
fn depth_ties_remain_unknown() {
    let map = crate::compare::metrics::Depth::from_pixel(4, 4, image::Luma([100]));
    assert_eq!(
        relation("nearer", [0., 0.], [1., 1.], &map).unwrap(),
        "uncertain"
    );
    assert_eq!(
        relation("left", [1., 0.], [0., 0.], &map).unwrap(),
        "reversed"
    );
}

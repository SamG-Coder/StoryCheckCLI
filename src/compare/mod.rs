#[cfg(feature = "ort")]
mod estimate;
mod landmarks;
pub(crate) mod metrics;
use crate::Result;
use image::{
    DynamicImage,
    imageops::{self, FilterType},
};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

pub fn estimate(model: &str, out: &str, paths: &[String]) -> Result<()> {
    #[cfg(feature = "ort")]
    return estimate::run(model, out, paths);
    #[cfg(not(feature = "ort"))]
    {
        let _ = (model, out, paths);
        Err("Build with --features ort for local ONNX inference".into())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    projection: PathBuf,
    section: usize,
    image: PathBuf,
    depth: PathBuf,
    #[serde(default)]
    points: BTreeMap<String, [f64; 2]>,
}
#[derive(Deserialize)]
struct Projection {
    scenes: Vec<Scene>,
}
#[derive(Deserialize)]
struct Scene {
    section: usize,
    scene: String,
    folder: Option<String>,
    #[serde(default)]
    objects: Vec<Object>,
}
#[derive(Deserialize)]
struct Object {
    name: String,
    depth: f64,
    depth_basis: String,
    unresolved: bool,
    conflicts: Vec<String>,
}

fn read_depth(path: &Path) -> Result<metrics::Depth> {
    match image::open(path)? {
        DynamicImage::ImageLuma16(data) => Ok(data),
        _ => Err(format!("Expected a 16-bit grayscale PNG at {}", path.display()).into()),
    }
}

fn compare_one(
    base: &Path,
    review: &Review,
    out: &Path,
    index: usize,
) -> Result<serde_json::Value> {
    let path = base.join(&review.projection);
    let projection: Projection = serde_json::from_slice(&fs::read(&path)?)?;
    let scene = projection
        .scenes
        .iter()
        .find(|s| s.section == review.section)
        .ok_or("Unknown section")?;
    let folder = scene
        .folder
        .as_ref()
        .ok_or("Section has no projected geometry")?;
    let source = path.parent().unwrap_or(base).join(folder);
    let expected = read_depth(&source.join("depth.png"))?;
    let mask = image::open(source.join("confidence.png"))?.into_luma8();
    let observed = read_depth(&base.join(&review.depth))?;
    let photo = base.join(&review.image);
    let (w, h) = image::image_dimensions(&photo)?;
    let aspect = w as f64 / h as f64;
    for (mw, mh) in [observed.dimensions(), expected.dimensions()] {
        if (mw as f64 / mh as f64 / aspect - 1.).abs() > 0.03 {
            return Err(format!(
                "{} framing mismatch. Supply aligned images within 3% aspect ratio.",
                scene.scene
            )
            .into());
        }
    }
    if expected.dimensions() != mask.dimensions() {
        return Err("Mismatched mask dimensions".into());
    }
    let objects = landmarks::measure(scene, review, &observed)?;
    let pairs = landmarks::order(&objects);
    let aligned = imageops::resize(
        &observed,
        expected.width(),
        expected.height(),
        FilterType::Nearest,
    );
    let (score, diff) = metrics::compare(&expected, &aligned, mask.as_raw());
    let folder = format!("review-{index:03}");
    let dir = out.join(&folder);
    fs::create_dir_all(&dir)?;
    let ext = match image::ImageReader::open(&photo)?
        .with_guessed_format()?
        .format()
    {
        Some(image::ImageFormat::Png) => "png",
        Some(image::ImageFormat::Jpeg) => "jpg",
        _ => return Err("Use a PNG or JPEG source".into()),
    };
    let file = format!("source.{ext}");
    fs::copy(photo, dir.join(&file))?;
    fs::copy(source.join("depth.png"), dir.join("expected.png"))?;
    fs::copy(base.join(&review.depth), dir.join("observed.png"))?;
    diff.save(dir.join("difference.png"))?;
    let corr = score.spearman.map_or("n/a".into(), |v| format!("{v:.3}"));
    println!(
        "{} · rho {corr} · {:.1}% frame · {} of {} pairs agree",
        scene.scene,
        score.fraction * 100.,
        pairs.iter().filter(|p| p.status == "agree").count(),
        pairs.len()
    );
    Ok(
        serde_json::json!({"scene":scene.scene,"section":scene.section,"folder":folder,"image":file,
        "score":score,"landmarks":objects,"pairs":pairs}),
    )
}

pub fn run(file: &str, out: &str) -> Result<()> {
    let reviews: Vec<Review> = crate::read_json(file)?;
    if reviews.is_empty() {
        return Err("Empty review list".into());
    }
    let base = Path::new(file).parent().unwrap_or(Path::new("."));
    let mut results = vec![];
    let dir = Path::new(out);
    for (i, r) in reviews.iter().enumerate() {
        results
            .push(compare_one(base, r, dir, i + 1).map_err(|e| format!("Review {}: {e}", i + 1))?);
    }
    fs::write(
        dir.join("comparison.json"),
        serde_json::to_vec_pretty(&results)?,
    )?;
    let data = serde_json::to_string(&results)?.replace('<', "\\u003c");
    fs::write(
        dir.join("index.html"),
        include_str!("viewer.html").replace("__DATA__", &data),
    )?;
    Ok(())
}

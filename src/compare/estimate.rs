//! Batch inference with the FP32 Depth Anything V2 Small ONNX export.
use crate::Result;
use image::{DynamicImage, ImageBuffer, Luma, imageops::FilterType};
use ort::{session::Session, value::Tensor};
use std::{fs, path::Path, time::Instant};

fn input_size(w: u32, h: u32, fast: bool) -> (u32, u32) {
    // Keep aspect ratio, cap the long edge at 924 and use complete ViT patches.
    let (short, long) = if fast { (294., 518.) } else { (518., 924.) };
    let scale = (short / w.min(h) as f32).min(long / w.max(h) as f32);
    let aligned = |d: u32| ((d as f32 * scale / 14.).round() as u32).max(1) * 14;
    (aligned(w), aligned(h))
}

fn infer(
    session: &mut Session,
    image: DynamicImage,
    fast: bool,
) -> Result<ImageBuffer<Luma<u16>, Vec<u16>>> {
    let (w, h) = input_size(image.width(), image.height(), fast);
    let rgb = image.resize_exact(w, h, FilterType::CatmullRom).into_rgb8();
    let n = (w * h) as usize;
    let mut data = vec![0f32; 3 * n];
    for (i, p) in rgb.pixels().enumerate() {
        for c in 0..3 {
            data[n * c + i] =
                (p[c] as f32 / 255. - [0.485, 0.456, 0.406][c]) / [0.229, 0.224, 0.225][c];
        }
    }
    let tensor = Tensor::from_array(([1, 3, h as usize, w as usize], data))?;
    let outputs = session.run(ort::inputs![tensor])?;
    let (shape, values) = outputs[0].try_extract_tensor::<f32>()?;
    if values.len() != n || !shape.ends_with(&[h as i64, w as i64]) {
        return Err(format!("Expected a single {w} × {h} proximity map, got {shape:?}").into());
    }
    let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
    for &v in values {
        if !v.is_finite() {
            return Err("Invalid model output".into());
        }
        lo = lo.min(v);
        hi = hi.max(v);
    }
    if hi <= lo {
        return Err("Flat model output".into());
    }
    let samples = values
        .iter()
        .map(|v| (1. + 65534. * (v - lo) / (hi - lo)).round() as u16)
        .collect();
    Ok(ImageBuffer::from_raw(w, h, samples).unwrap())
}

pub fn run(model: &str, out: &str, paths: &[String]) -> Result<()> {
    let fast = paths.first().is_some_and(|s| s == "--fast");
    let paths = &paths[usize::from(fast)..];
    if paths.is_empty() {
        return Err("Provide at least one image".into());
    }
    let library = std::env::var_os("ORT_DYLIB_PATH")
        .ok_or("Set ORT_DYLIB_PATH to an absolute path to ONNX Runtime 1.23+ first")?;
    if !Path::new(&library).is_absolute() {
        return Err("Use an absolute ORT_DYLIB_PATH".into());
    }
    ort::init_from(library)?.commit();
    let start = Instant::now();
    let mut session = Session::builder()?
        .with_intra_threads(4)?
        .commit_from_file(model)?;
    println!("Session loaded in {:.0?}", start.elapsed());
    fs::create_dir_all(out)?;
    let mut names = std::collections::HashSet::new();
    for path in paths {
        let start = Instant::now();
        let stem = Path::new(path)
            .file_stem()
            .ok_or("Missing filename")?
            .to_string_lossy();
        if !names.insert(stem.to_lowercase()) {
            return Err("Use unique image stems within a batch".into());
        }
        let dest = Path::new(out).join(format!("{stem}.depth.png"));
        let map = infer(&mut session, image::open(path)?, fast)?;
        map.save(&dest)?;
        println!(
            "{} × {} · {:.0?} · {}",
            map.width(),
            map.height(),
            start.elapsed(),
            dest.display()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn model_shapes_use_whole_patches() {
        assert_eq!(input_size(1672, 941, false), (924, 518));
        assert_eq!(input_size(1672, 941, true), (518, 294));
        assert_eq!(input_size(941, 1672, false), (518, 924));
    }
}

//! YOLOv8 COCO masks. One reusable ONNX session per batch.
use crate::Result;
use image::{GrayImage, Luma, RgbImage, imageops};
use ort::{session::Session, value::Tensor};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

const LABELS: &str = "person,bicycle,car,motorcycle,airplane,bus,train,truck,boat,traffic light,fire hydrant,stop sign,parking meter,bench,bird,cat,dog,horse,sheep,cow,elephant,bear,zebra,giraffe,backpack,umbrella,handbag,tie,suitcase,frisbee,skis,snowboard,sports ball,kite,baseball bat,baseball glove,skateboard,surfboard,tennis racket,bottle,wine glass,cup,fork,knife,spoon,bowl,banana,apple,sandwich,orange,broccoli,carrot,hot dog,pizza,donut,cake,chair,couch,potted plant,bed,dining table,toilet,tv,laptop,mouse,remote,keyboard,cell phone,microwave,oven,toaster,sink,refrigerator,book,clock,vase,scissors,teddy bear,hair drier,toothbrush";

#[derive(Serialize, Deserialize)]
pub struct Detection {
    pub label: String,
    pub score: f32,
    pub bounds: [f32; 4],
    pub pixels: usize,
}
struct Proposal {
    class: usize,
    score: f32,
    rect: [f32; 4],
    index: usize,
}

fn overlap(a: [f32; 4], b: [f32; 4]) -> f32 {
    let area = |r: [f32; 4]| (r[2] - r[0]) * (r[3] - r[1]);
    let intersect =
        (a[2].min(b[2]) - a[0].max(b[0])).max(0.) * (a[3].min(b[3]) - a[1].max(b[1])).max(0.);
    intersect / (area(a) + area(b) - intersect).max(1e-6)
}

fn suppress(values: &[f32], n: usize) -> Vec<Proposal> {
    let mut list = vec![];
    for i in 0..n {
        let at = |c: usize| values[c * n + i];
        let mut class = 0;
        for c in 1..80 {
            if at(c + 4) > at(class + 4) {
                class = c
            }
        }
        let score = at(class + 4);
        if score < 0.30 {
            continue;
        }
        let (x, y, w, h) = (at(0), at(1), at(2) * 0.5, at(3) * 0.5);
        list.push(Proposal {
            class,
            score,
            rect: [x - w, y - h, x + w, y + h],
            index: i,
        });
    }
    list.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut keep: Vec<Proposal> = vec![];
    for p in list {
        if !keep
            .iter()
            .any(|q| q.class == p.class && overlap(q.rect, p.rect) > 0.5)
        {
            keep.push(p)
        }
        if keep.len() == 100 {
            break;
        }
    }
    keep
}

fn detect(session: &mut Session, image: &RgbImage) -> Result<(Vec<Detection>, GrayImage)> {
    let factor = 640. / image.width().max(image.height()) as f32;
    let size = |d: u32| ((d as f32 * factor).round() as u32).clamp(1, 640);
    let short = imageops::thumbnail(image, size(image.width()), size(image.height()));
    let (w, h) = short.dimensions();
    let (dx, dy) = ((640 - w) / 2, (640 - h) / 2);
    let mut data = vec![114f32 / 255.; 640 * 640 * 3];
    for (x, y, p) in short.enumerate_pixels() {
        for c in 0..3 {
            data[c * 640 * 640 + ((y + dy) * 640 + x + dx) as usize] = p[c] as f32 / 255.;
        }
    }
    let input = Tensor::from_array(([1usize, 3, 640, 640], data))?;
    let outputs = session.run(ort::inputs![input])?;
    if outputs.len() < 2 {
        return Err("Expected detections and mask prototypes".into());
    }
    let (shape, boxes) = outputs[0].try_extract_tensor::<f32>()?;
    let (ps, proto) = outputs[1].try_extract_tensor::<f32>()?;
    if shape.len() != 3 || shape[0] != 1 || shape[1] != 116 || !ps.ends_with(&[32, 160, 160]) {
        return Err(format!("Expected YOLOv8-seg export, got {shape:?}, {ps:?}").into());
    }
    let n = shape[2] as usize;
    let mut mask = GrayImage::new(w, h);
    let mut detections = vec![];
    for p in suppress(boxes, n) {
        let [x1, y1, x2, y2] = p.rect;
        let bx = |x: f32| (x - dx as f32).clamp(0., w as f32);
        let by = |y: f32| (y - dy as f32).clamp(0., h as f32);
        let bounds = [
            bx(x1) / w as f32,
            by(y1) / h as f32,
            bx(x2) / w as f32,
            by(y2) / h as f32,
        ];
        let mut pixels = 0;
        // Compute prototype dot products only inside a retained box.
        for y in (by(y1) as u32..by(y2) as u32).step_by(4) {
            for x in (bx(x1) as u32..bx(x2) as u32).step_by(4) {
                let offset = (((y + dy) / 4) * 160 + (x + dx) / 4) as usize;
                let logit: f32 = (0..32)
                    .map(|c| boxes[(84 + c) * n + p.index] * proto[c * 25600 + offset])
                    .sum();
                if logit <= 0. {
                    continue;
                }
                for yy in y..(y + 4).min(by(y2) as u32) {
                    for xx in x..(x + 4).min(bx(x2) as u32) {
                        let slot = mask.get_pixel_mut(xx, yy);
                        if slot[0] == 0 {
                            *slot = Luma([detections.len() as u8 + 1]);
                            pixels += 1
                        }
                    }
                }
            }
        }
        if pixels > 0 {
            detections.push(Detection {
                label: LABELS.split(',').nth(p.class).unwrap().into(),
                score: p.score,
                bounds,
                pixels,
            })
        }
    }
    Ok((detections, mask))
}

pub fn run(model: &str, out: &str, paths: &[String]) -> Result<()> {
    let library = std::env::var_os("ORT_DYLIB_PATH").ok_or("Set ORT_DYLIB_PATH")?;
    if !Path::new(&library).is_absolute() {
        return Err("Use an absolute ORT_DYLIB_PATH".into());
    }
    ort::init_from(library)?.commit();
    let mut session = Session::builder()?
        .with_intra_threads(4)?
        .commit_from_file(model)?;
    let dir = Path::new(out);
    fs::create_dir_all(dir)?;
    for path in paths {
        let stem = Path::new(path)
            .file_stem()
            .ok_or("Missing filename")?
            .to_string_lossy();
        let img = image::open(path)?.into_rgb8();
        let (detections, mask) = detect(&mut session, &img)?;
        mask.save(dir.join(format!("{stem}.mask.png")))?;
        fs::write(
            dir.join(format!("{stem}.objects.json")),
            serde_json::to_vec_pretty(&detections)?,
        )?;
        println!(
            "{stem} · {}",
            detections
                .iter()
                .map(|x| format!("{} {:.2}", x.label, x.score))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    Ok(())
}

#[test]
fn duplicate_boxes_are_class_specific() {
    let mut v = vec![0.; 116 * 3];
    v[6..12].fill(10.);
    v[12] = 0.88;
    v[13] = 0.65;
    v[17] = 0.7;
    let kept = suppress(&v, 3);
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[0].index, 0);
}

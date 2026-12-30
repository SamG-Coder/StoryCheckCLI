//! Thin light horizontal strokes on a dark surface, inside annotated search areas.
use crate::Result;
use image::GrayImage;

pub fn find(img: &GrayImage, areas: &[[f64; 4]]) -> Result<Vec<[f64; 2]>> {
    let (w, h) = (img.width() as f64, img.height() as f64);
    let gap = (h * 0.008).round().max(2.) as u32;
    let mut hits = vec![];
    for &[l, t, r, b] in areas {
        if ![l, t, r, b].iter().all(|x| (0.0..=1.0).contains(x)) || l >= r || t >= b {
            return Err("Invalid search rectangle".into());
        }
        let (left, right) = ((l * w) as u32, (r * w) as u32);
        let mut last = None;
        for y in ((t * h) as u32).max(gap)..((b * h) as u32).min(img.height().saturating_sub(gap)) {
            let mut sum = 0u64;
            let mut count = 0;
            for x in left..right {
                let pixel = |row| img.get_pixel(x, row)[0];
                let background = pixel(y - gap).max(pixel(y + gap));
                if background < 110 && pixel(y) > background + 45 {
                    sum += x as u64;
                    count += 1;
                }
            }
            if count >= 4 && count * 3 >= right - left {
                if last.is_none_or(|prev| y - prev > gap) {
                    hits.push([sum as f64 / count as f64 / w, y as f64 / h]);
                }
                last = Some(y);
            }
        }
    }
    Ok(hits)
}

#[test]
fn ignores_vertical_edges_and_groups_rows() {
    let img = GrayImage::from_fn(100, 100, |x, y| {
        image::Luma([if x < 5 || (30..32).contains(&y) || y == 65 {
            200
        } else {
            30
        }])
    });
    assert_eq!(find(&img, &[[0., 0., 1., 1.]]).unwrap().len(), 2);
}

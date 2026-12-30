use super::{Frame, H, Placement, W};
use crate::Result;
use png::{BitDepth, ColorType, Compression, Encoder};
use std::{fs::File, io::BufWriter, path::Path};

fn save(path: &Path, bits: BitDepth, bytes: &[u8]) -> Result<()> {
    let mut writer = BufWriter::new(File::create(path)?);
    let mut encoder = Encoder::new(&mut writer, W as u32, H as u32);
    encoder.set_color(ColorType::Grayscale);
    encoder.set_depth(bits);
    encoder.set_compression(Compression::Fast);
    let mut png = encoder.write_header()?;
    png.write_image_data(bytes)?;
    png.finish()?;
    std::io::Write::flush(&mut writer)?;
    Ok(())
}

pub(super) fn buffers(dir: &Path, f: &Frame, items: &[Placement]) -> Result<()> {
    let mut bytes = Vec::with_capacity(W * H * 2);
    for (name, data) in [("depth", &f.z), ("ids", &f.ids)] {
        bytes.clear();
        bytes.extend(data.iter().flat_map(|v| v.to_be_bytes()));
        save(&dir.join(format!("{name}.png")), BitDepth::Sixteen, &bytes)?;
    }
    let mask =
        |name: &str, data: &[u8]| save(&dir.join(format!("{name}.png")), BitDepth::Eight, data);
    mask("conflicts", &f.conflicts)?;
    bytes.clear();
    bytes.extend(f.ids.iter().map(|&id| if id == 0 { 255 } else { 0 }));
    mask("unknown", &bytes)?;
    let mut scores = vec![0];
    scores.extend(items.iter().map(Placement::confidence));
    bytes.clear();
    bytes.extend(f.ids.iter().map(|&id| scores[id as usize]));
    mask("confidence", &bytes)?;

    // Display only. Fill gaps with a flat ground plane converging on the horizon.
    bytes.clear();
    for (row, samples) in f.z.chunks_exact(W).enumerate() {
        let floor = ((row as f32 / H as f32 - 0.534) / 0.44)
            .clamp(0., 1.)
            .powf(1. / 1.3);
        let base = (floor * 245.) as u8;
        bytes.extend(
            samples
                .iter()
                .map(|&z| if z == 0 { base } else { (z >> 8) as u8 }),
        );
    }
    mask("preview", &bytes)
}

//! Software z-buffer with scanline primitives in a 960 × 540 design space.
use super::Placement;
pub(super) const W: usize = 960;
pub(super) const H: usize = 540;
pub(super) struct Frame {
    pub z: Vec<u16>,
    pub ids: Vec<u16>,
    pub conflicts: Vec<u8>,
}
impl Frame {
    pub fn new() -> Self {
        Self {
            z: vec![0; W * H],
            ids: vec![0; W * H],
            conflicts: vec![0; W * H],
        }
    }
    pub fn brush<'a>(&'a mut self, p: &Placement) -> Brush<'a> {
        Brush {
            frame: self,
            id: p.id,
            conflict: !p.conflicts.is_empty(),
            depth: p.depth,
        }
    }
}

pub(super) struct Brush<'a> {
    frame: &'a mut Frame,
    id: u16,
    conflict: bool,
    pub depth: f32,
}

impl Brush<'_> {
    // Zero is reserved for unknown space. Larger samples are closer.
    pub fn span(&mut self, y: i32, left: f32, right: f32, z: f32) {
        if !(0..H as i32).contains(&y) {
            return;
        }
        let value = (1. + (1. - z.clamp(0., 1.)) * 65534.).round() as u16;
        let offset = y as usize * W;
        for x in (left.round() as usize)..(right.round() as usize).min(W) {
            let i = offset + x;
            if self.conflict {
                self.frame.conflicts[i] = 255
            }
            if value > self.frame.z[i] {
                self.frame.z[i] = value;
                self.frame.ids[i] = self.id;
            }
        }
    }
    pub fn ellipse(&mut self, x: f32, y: f32, rx: f32, ry: f32, z: f32) {
        for row in (y - ry).floor() as i32..=(y + ry).ceil() as i32 {
            let t = (row as f32 - y) / ry;
            let width = rx * (1. - t * t).max(0.).sqrt();
            self.span(row, x - width, x + width, z + 0.009 * t * t);
        }
    }
    pub fn quad(
        &mut self,
        top: f32,
        bottom: f32,
        upper: (f32, f32),
        lower: (f32, f32),
        z: f32,
        delta: f32,
    ) {
        let start = top.round() as i32;
        let end = bottom.round() as i32;
        for y in start..end {
            let t = (y - start) as f32 / (end - start) as f32;
            self.span(
                y,
                upper.0 + (lower.0 - upper.0) * t,
                upper.1 + (lower.1 - upper.1) * t,
                z + delta * t,
            );
        }
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, z: f32) {
        self.quad(y, y + h, (x, x + w), (x, x + w), z, 0.);
    }
    pub fn stroke(&mut self, a: (f32, f32), b: (f32, f32), width: f32, z: f32) {
        let n = (a.0 - b.0).abs().max((a.1 - b.1).abs()).ceil().max(1.) as usize;
        for k in 0..=n {
            let t = k as f32 / n as f32;
            let x = a.0 + (b.0 - a.0) * t;
            let y = a.1 + (b.1 - a.1) * t;
            self.ellipse(x, y, width, width, z);
        }
    }
}

//! Stage B: scene graph to per-pixel, normalised depth and audit buffers.
mod export;
mod raster;
mod shapes;
mod solve;
#[cfg(test)]
mod tests;

use crate::{Report, Result};
use raster::{Frame, H, W};
use serde::Serialize;
use std::{fs, path::Path};

#[derive(Serialize)]
struct Placement {
    id: u16,
    name: String,
    shape: &'static str,
    x: f32,
    base_y: f32,
    depth: f32,
    depth_basis: &'static str,
    horizontal_ordered: bool,
    vertical_ordered: bool,
    unresolved: bool,
    conflicts: Vec<&'static str>,
    visible_pixels: usize,
}

impl Placement {
    fn new(i: usize, name: &str) -> Self {
        Self {
            id: (i + 1) as u16,
            name: name.into(),
            shape: shapes::classify(name),
            x: 0.,
            base_y: 0.,
            depth: 0.,
            depth_basis: "default",
            horizontal_ordered: false,
            vertical_ordered: false,
            unresolved: false,
            conflicts: vec![],
            visible_pixels: 0,
        }
    }
    fn confidence(&self) -> u8 {
        if !self.conflicts.is_empty() {
            return 16;
        }
        if self.unresolved {
            return 40;
        }
        match self.depth_basis {
            "observer cue" => 224,
            "relative order" => 144,
            _ => 64,
        }
    }
}

fn render(items: &mut [Placement]) -> Frame {
    let mut frame = Frame::new();
    for p in items.iter() {
        shapes::draw(&mut frame.brush(p), p);
    }
    for p in items.iter_mut() {
        p.visible_pixels = 0;
    }
    for &id in &frame.ids {
        if id != 0 {
            items[id as usize - 1].visible_pixels += 1;
        }
    }
    frame
}

pub fn write(report: &Report, out: &Path) -> Result<bool> {
    let mut entries = vec![];
    let mut conflicts = 0;
    let mut rendered = 0;
    for (i, scene) in report.scenes.iter().enumerate() {
        let graph = &scene.graph;
        if graph.objects.is_empty() {
            entries.push(serde_json::json!({"scene":scene.name,"section":i+1,"status":"no recognised objects"}));
            continue;
        }
        if graph.objects.len() > u16::MAX as usize {
            return Err("Too many objects for 16-bit IDs".into());
        }
        let mut items = solve::layout(graph);
        let frame = render(&mut items);
        let folder = format!("scene-{:03}", i + 1);
        let dir = out.join(&folder);
        fs::create_dir_all(&dir)?;
        export::buffers(&dir, &frame, &items)?;
        let conflict = items.iter().any(|p| !p.conflicts.is_empty());
        conflicts += usize::from(conflict);
        rendered += 1;
        let visible: usize = items.iter().map(|p| p.visible_pixels).sum();
        entries.push(
            serde_json::json!({"scene":scene.name,"section":i+1,"folder":folder,
            "status":if conflict{"conflict"}else{"estimated"},
            "unknown_pixels":W*H-visible,"objects":items,"evidence":graph.edges}),
        );
    }
    let index = serde_json::json!({"title":report.world.title,"width":W,"height":H,
        "encoding":"depth.png is 16-bit grayscale. 0 = unknown. depth = 1 - (sample - 1) / 65534. Coordinates and distances are estimates.",
        "scenes":entries});
    fs::write(
        out.join("projection.json"),
        serde_json::to_vec_pretty(&index)?,
    )?;
    let data = serde_json::to_string(&index)?.replace('<', "\\u003c");
    fs::write(
        out.join("index.html"),
        include_str!("viewer.html").replace("__DATA__", &data),
    )?;
    println!(
        "{rendered}/{} scenes rendered · {conflicts} conflicting scenes · {}",
        report.scenes.len(),
        out.join("index.html").display()
    );
    Ok(conflicts > 0)
}

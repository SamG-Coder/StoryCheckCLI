use super::*;
use crate::{graph::Graph, rhythm::sentences};

fn layout(text: &str) -> Vec<Placement> {
    solve::layout(&Graph::extract(&sentences(1, text), None))
}

#[test]
fn three_axes_and_occlusion() {
    let p = layout(
        "The fence stood in front of the house. The tree stood behind the house. The tree stood left of the fence. The house was above the fence.",
    );
    let get = |n| p.iter().find(|p| p.name == n).unwrap();
    assert!(get("fence").depth < get("house").depth && get("house").depth < get("tree").depth);
    assert!(get("tree").x < get("fence").x && get("house").base_y < get("fence").base_y);
    for order in [["fence", "tree"], ["tree", "fence"]] {
        let mut f = Frame::new();
        for name in order {
            let p = get(name);
            f.brush(p).span(0, 0., 1., p.depth);
        }
        assert_eq!(f.ids[0], get("fence").id);
        assert_eq!(f.z[1], 0);
    }
}

#[test]
fn conflicting_component_does_not_poison_the_scene() {
    let p = layout(
        "The barn was behind the shed. The shed was behind the wall. The wall was behind the barn. A boat floated in the middle distance.",
    );
    for item in p {
        if item.name == "boat" {
            assert!(item.conflicts.is_empty())
        } else {
            assert_eq!(item.conflicts, ["depth"])
        }
    }
}

#[test]
fn incompatible_layers_and_ambiguous_anchor() {
    let p = layout(
        "A boat floated in the foreground. A boat floated in the distance. A tree stood behind it.",
    );
    assert_eq!(p[0].conflicts, ["depth"]);
    assert!(p[1].unresolved);
    assert_eq!(p[1].depth_basis, "default");
}

#[test]
fn projection_repeats_exactly() {
    let mut items = layout(
        "In the foreground, reeds grew. A boat floated in the middle distance. A tower stood on the horizon. A ridge rose behind the tower.",
    );
    let a = render(&mut items);
    assert!(items.iter().all(|p| p.visible_pixels > 0));
    assert_eq!(items.len(), 4);
    let b = render(&mut items);
    assert_eq!(a.z, b.z);
    assert_eq!(a.ids, b.ids);
}

#[test]
fn png_round_trip_preserves_samples_and_unknowns() {
    use std::{fs, io::Cursor};
    let dir = std::env::temp_dir().join(format!(
        "storycheck-depth-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let mut items = layout("A boat floated in the middle distance.");
    let f = render(&mut items);
    export::buffers(&dir, &f, &items).unwrap();
    for name in [
        "depth",
        "ids",
        "unknown",
        "confidence",
        "conflicts",
        "preview",
    ] {
        let path = dir.join(format!("{name}.png"));
        let mut reader = png::Decoder::new(Cursor::new(fs::read(&path).unwrap()))
            .read_info()
            .unwrap();
        let mut bytes = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut bytes).unwrap();
        assert_eq!((info.width, info.height), (W as u32, H as u32));
        if matches!(name, "depth" | "ids") {
            let expected = if name == "depth" { &f.z } else { &f.ids };
            assert_eq!(info.bit_depth, png::BitDepth::Sixteen);
            assert!(
                bytes
                    .chunks_exact(2)
                    .map(|b| u16::from_be_bytes([b[0], b[1]]))
                    .eq(expected.iter().copied())
            );
        } else if name == "unknown" {
            assert!(
                bytes
                    .iter()
                    .zip(&f.ids)
                    .all(|(&v, &id)| (v == 255) == (id == 0))
            );
        }
        fs::remove_file(path).unwrap();
    }
    fs::remove_dir(dir).unwrap();
}

//! Image landmarks are reviewed inputs. A missing annotation is not a missing object.
use super::{Review, Scene, metrics};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize)]
pub struct Sample {
    pub point: Option<[f64; 2]>,
    pub proximity: Option<f64>,
    pub expected: f64,
    pub state: &'static str,
}

#[derive(Serialize)]
pub struct Pair {
    pub near: String,
    pub far: String,
    pub status: &'static str,
}

pub fn measure(
    scene: &Scene,
    review: &Review,
    map: &metrics::Depth,
) -> crate::Result<BTreeMap<String, Sample>> {
    for (name, pt) in &review.points {
        if !scene.objects.iter().any(|o| o.name == *name)
            || pt.iter().any(|x| !(0.0..=1.0).contains(x))
        {
            return Err(format!("Unknown object or invalid coordinates for {name}").into());
        }
    }
    let mut samples = BTreeMap::new();
    for object in &scene.objects {
        let point = review.points.get(&object.name).copied();
        let proximity = point.and_then(|pt| metrics::sample(map, pt));
        let state = if !object.conflicts.is_empty() {
            "conflict"
        } else if object.unresolved {
            "unresolved"
        } else if object.depth_basis == "default" {
            "default"
        } else if point.is_none() {
            "unmarked"
        } else if proximity.is_none() {
            "no sample"
        } else {
            "scored"
        };
        samples.insert(
            object.name.clone(),
            Sample {
                point,
                proximity,
                expected: object.depth,
                state,
            },
        );
    }
    Ok(samples)
}

pub fn order(samples: &BTreeMap<String, Sample>) -> Vec<Pair> {
    let mut rows: Vec<_> = samples
        .iter()
        .filter(|(_, s)| s.state == "scored")
        .collect();
    rows.sort_by(|a, b| a.1.expected.total_cmp(&b.1.expected));
    let mut pairs = vec![];
    for (i, &(a, near)) in rows.iter().enumerate() {
        for &(b, far) in &rows[i + 1..] {
            if far.expected - near.expected < 0.01 {
                continue;
            }
            let diff = near.proximity.unwrap() - far.proximity.unwrap();
            let status = if diff.abs() < 0.01 {
                "uncertain"
            } else if diff > 0. {
                "agree"
            } else {
                "reversed"
            };
            pairs.push(Pair {
                near: a.clone(),
                far: b.clone(),
                status,
            });
        }
    }
    pairs
}

#[test]
fn weak_differences_and_conflicts_do_not_pass() {
    let mut samples = BTreeMap::new();
    for (name, expected, value, state) in [
        ("a", 0.1, 0.6, "scored"),
        ("b", 0.2, 0.8, "scored"),
        ("c", 0.3, 0.595, "scored"),
        ("d", 0.4, 0.1, "conflict"),
    ] {
        samples.insert(
            name.into(),
            Sample {
                point: None,
                proximity: Some(value),
                expected,
                state,
            },
        );
    }
    assert_eq!(
        order(&samples).iter().map(|p| p.status).collect::<Vec<_>>(),
        ["reversed", "uncertain", "agree"]
    );
}

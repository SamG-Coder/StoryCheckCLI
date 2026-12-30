//! One ordered coordinate per axis. Bounds are artistic priors, never metric distances.
use super::Placement;
use crate::graph::{Graph, Target};
use std::collections::{BTreeMap, VecDeque};

struct Axis {
    bounds: Vec<(f32, f32)>,
    preferred: Vec<f32>,
    after: Vec<Vec<usize>>,
    before: Vec<Vec<usize>>,
}

impl Axis {
    fn new(count: usize, min: f32, max: f32) -> Self {
        Self {
            bounds: vec![(min, max); count],
            preferred: vec![0.5; count],
            after: vec![vec![]; count],
            before: vec![vec![]; count],
        }
    }
    fn order(&mut self, a: usize, b: usize) {
        self.after[a].push(b);
        self.before[b].push(a);
    }
    fn constrain(&mut self, i: usize, min: f32, max: f32) {
        let (lo, hi) = self.bounds[i];
        self.bounds[i] = (lo.max(min), hi.min(max));
    }

    // Isolate failures by connected component. A cycle in one group must not
    // discard unrelated placements. Traverse edges iteratively for long chains.
    fn solve(&self, spacing: f32, axis: &'static str, items: &mut [Placement]) -> Vec<f32> {
        let mut result = self.preferred.clone();
        let mut seen = vec![false; items.len()];
        let mut degree: Vec<_> = self.before.iter().map(Vec::len).collect();
        let mut high = vec![0.; items.len()];
        for root in 0..items.len() {
            if seen[root] {
                continue;
            }
            let mut component = vec![root];
            seen[root] = true;
            let mut pos = 0;
            while pos < component.len() {
                let i = component[pos];
                for &j in self.after[i].iter().chain(&self.before[i]) {
                    if !seen[j] {
                        seen[j] = true;
                        component.push(j)
                    }
                }
                pos += 1;
            }
            let mut queue: VecDeque<_> = component
                .iter()
                .copied()
                .filter(|&i| degree[i] == 0)
                .collect();
            let mut order = Vec::new();
            while let Some(i) = queue.pop_front() {
                order.push(i);
                for &j in &self.after[i] {
                    degree[j] -= 1;
                    if degree[j] == 0 {
                        queue.push_back(j)
                    }
                }
            }
            let mut solved = false;
            if order.len() == component.len() {
                // Prefer wide separation but allow tightly packed objects.
                for pass in 0..16 {
                    let gap = spacing / ((1u32 << pass) as f32);
                    for &i in order.iter().rev() {
                        high[i] = self.after[i]
                            .iter()
                            .fold(self.bounds[i].1, |hi, &j| hi.min(high[j] - gap));
                    }
                    if order.iter().any(|&i| high[i] < self.bounds[i].0) {
                        continue;
                    }
                    for &i in &order {
                        let low = self.before[i]
                            .iter()
                            .fold(self.bounds[i].0, |lo, &j| lo.max(result[j] + gap));
                        result[i] = self.preferred[i].max(low).min(high[i]);
                    }
                    solved = true;
                    break;
                }
            }
            if !solved {
                for i in component {
                    items[i].conflicts.push(axis)
                }
            }
        }
        result
    }
}

pub(super) fn layout(graph: &Graph) -> Vec<Placement> {
    let ids: BTreeMap<_, _> = graph
        .objects
        .keys()
        .enumerate()
        .map(|(i, k)| (k, i))
        .collect();
    let mut items: Vec<_> = graph
        .objects
        .keys()
        .enumerate()
        .map(|(i, name)| Placement::new(i, name))
        .collect();
    let n = items.len();
    let mut x = Axis::new(n, 0.12, 0.88);
    let mut y = Axis::new(n, 0.24, 0.97);
    let mut z = Axis::new(n, 0.04, 0.985);
    let mut groups: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, p) in items.iter().enumerate() {
        groups.entry(p.shape).or_default().push(i);
        // Stable composition defaults independent of the order of sentences.
        x.preferred[i] = match p.shape {
            "tower" => 0.72,
            "boat" => 0.38,
            "house" => 0.56,
            "tree" => 0.29,
            "fence" | "ridge" | "reeds" | "sky" | "ground" => 0.5,
            _ => 0.2 + 0.6 * ((i as f32 * 0.618 + 0.33) % 1.0),
        };
        z.preferred[i] = match p.shape {
            "sky" => 0.985,
            "ridge" => 0.93,
            "reeds" => 0.1,
            "fence" => 0.26,
            "tree" => 0.58,
            _ => 0.5,
        };
    }
    for group in groups.values().filter(|g| g.len() > 1) {
        for (rank, &i) in group.iter().enumerate() {
            x.preferred[i] = (rank + 1) as f32 / (group.len() + 1) as f32;
        }
    }
    for e in &graph.edges {
        let i = ids[&e.subject];
        match &e.target {
            Target::Observer => {
                let (lo, hi) = match e.relation {
                    "near" => (0.06, 0.24),
                    "middle distance" => (0.34, 0.62),
                    "far" => (0.72, 0.97),
                    "on horizon" => (0.84, 0.97),
                    _ => continue,
                };
                z.constrain(i, lo, hi);
                items[i].depth_basis = "observer cue";
            }
            Target::Object { name } => {
                let j = ids[name];
                match e.relation {
                    "behind" | "beyond" => z.order(j, i),
                    "in front of" => z.order(i, j),
                    "left of" => x.order(i, j),
                    "right of" => x.order(j, i),
                    "above" => y.order(i, j),
                    "below" => y.order(j, i),
                    _ => continue,
                }
            }
            Target::Unresolved { .. } => items[i].unresolved = true,
        }
    }
    let depths = z.solve(0.18, "depth", &mut items);
    let xs = x.solve(0.3, "horizontal", &mut items);
    for (i, &d) in depths.iter().enumerate() {
        y.preferred[i] = 0.534 + 0.44 * (1. - d).powf(1.3);
    }
    let ys = y.solve(0.21, "vertical", &mut items);
    for (i, p) in items.iter_mut().enumerate() {
        p.depth = depths[i];
        p.x = xs[i];
        p.base_y = ys[i];
        p.horizontal_ordered = !x.before[i].is_empty() || !x.after[i].is_empty();
        p.vertical_ordered = !y.before[i].is_empty() || !y.after[i].is_empty();
        if p.depth_basis == "default" && (!z.before[i].is_empty() || !z.after[i].is_empty()) {
            p.depth_basis = "relative order";
        }
    }
    items
}

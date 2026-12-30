//! One graph per heading. The source text, not the fact sheet, supplies the edges.
mod parse;
mod svg;

use crate::{Report, rhythm::Sentence, world::View};
use serde::Serialize;
use std::{collections::BTreeMap, fs, path::Path};

#[derive(Default, Serialize)]
pub struct Graph {
    pub objects: BTreeMap<String, Object>,
    pub edges: Vec<Edge>,
}

#[derive(Default, Serialize)]
pub struct Object {
    pub materials: Vec<String>,
    pub colours: Vec<String>,
    pub sentences: Vec<usize>,
}

#[derive(Serialize)]
pub struct Edge {
    pub subject: String,
    pub relation: &'static str,
    pub target: Target,
    pub sentence: usize,
    pub line: usize,
    pub evidence: String,
    pub conflict_with: Option<usize>,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Target {
    Object {
        name: String,
    },
    Observer,
    Unresolved {
        word: String,
        candidates: Vec<String>,
    },
}

impl Target {
    pub fn label(&self) -> String {
        match self {
            Self::Object { name } => name.clone(),
            Self::Observer => "observer".into(),
            Self::Unresolved { word, candidates } if candidates.is_empty() => format!("{word} ?"),
            Self::Unresolved { candidates, .. } => format!("{} ?", candidates.join(" / ")),
        }
    }
}

impl Graph {
    pub fn extract(rows: &[Sentence], view: Option<&View>) -> Self {
        let mut graph = Graph::default();
        let mut recent = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            parse::sentence(&mut graph, view, row, i + 1, &mut recent);
        }
        graph.check_order();
        graph
    }

    // Normalise inverse statements before comparing them, so "A behind B"
    // and "B in front of A" agree. Only compare named endpoints.
    fn check_order(&mut self) {
        let mut seen = BTreeMap::new();
        for edge in &mut self.edges {
            let Target::Object { name } = &edge.target else {
                continue;
            };
            let (axis, reverse) = match edge.relation {
                "in front of" => ("depth", false),
                "behind" => ("depth", true),
                "left of" => ("horizontal", false),
                "right of" => ("horizontal", true),
                "above" => ("vertical", false),
                "below" => ("vertical", true),
                _ => continue,
            };
            let (a, b) = if reverse {
                (name, &edge.subject)
            } else {
                (&edge.subject, name)
            };
            edge.conflict_with = seen.get(&(axis, b, a)).copied();
            seen.entry((axis, a, b)).or_insert(edge.sentence);
        }
    }
}

pub fn write(report: &Report, dir: &Path) -> crate::Result<()> {
    let scenes: Vec<_> = report
        .scenes
        .iter()
        .enumerate()
        .map(|(i, s)| serde_json::json!({"section":i+1,"name":s.name,"graph":s.graph}))
        .collect();
    fs::write(
        dir.join("graph.json"),
        serde_json::to_string_pretty(&scenes)?,
    )?;
    fs::write(dir.join("graph.svg"), svg::render(report))?;
    Ok(())
}

#[cfg(test)]
mod tests;

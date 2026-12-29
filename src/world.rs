use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct World {
    pub title: String,
    #[serde(default)]
    pub facts: Vec<Fact>,
    #[serde(default)]
    pub views: BTreeMap<String, View>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Fact {
    pub subject: String,
    pub property: String,
    pub value: String,
    pub alternatives: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    pub camera: String,
    pub columns: [String; 3],
    pub details: String,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Review {
    pub image: String,
    pub points: BTreeMap<String, [f64; 2]>,
    #[serde(default)]
    pub observations: BTreeMap<String, String>,
}
pub type Reviews = BTreeMap<String, Review>;

#[derive(Serialize, Debug)]
pub struct Finding {
    pub kind: &'static str,
    pub scene: String,
    pub sentence: Option<usize>,
    pub section: Option<usize>,
    pub message: String,
}

pub struct Rule {
    pub scene: Option<String>,
    pub pattern: Regex,
    pub message: String,
}

fn distinct<'a>(items: impl IntoIterator<Item = &'a String>) -> bool {
    let mut seen = HashSet::new();
    items
        .into_iter()
        .all(|s| !s.trim().is_empty() && seen.insert(s.trim().to_lowercase()))
}

impl Fact {
    pub fn key(&self) -> String {
        format!("{}.{}", self.subject, self.property)
    }
    fn rule(&self) -> Result<Rule, String> {
        if self.subject.trim().is_empty()
            || self.property.trim().is_empty()
            || self.alternatives.is_empty()
            || !distinct(self.alternatives.iter().chain([&self.value]))
        {
            return Err(format!(
                "Invalid fact or duplicate values for {}",
                self.key()
            ));
        }
        let subject = regex::escape(&self.subject);
        let property = regex::escape(&self.property);
        let wrong = self
            .alternatives
            .iter()
            .map(|s| regex::escape(s))
            .collect::<Vec<_>>()
            .join("|");
        let verb = r"(?:is|was|were|are)";
        let pattern = format!(
            r"(?i)\b(?:{subject}(?:['’]s)?\s+{property}\s+{verb}\s+(?:{wrong})|{subject}\s+{verb}\s+(?:made of\s+)?(?:{wrong})|(?:{wrong})\s+{subject})\b"
        );
        Ok(Rule {
            scene: None,
            pattern: Regex::new(&pattern).map_err(|e| e.to_string())?,
            message: format!("Expected {} = {}", self.key(), self.value),
        })
    }
}

impl World {
    pub fn rules(&self) -> Result<Vec<Rule>, String> {
        let mut keys = HashSet::new();
        let mut rules = Vec::new();
        for fact in &self.facts {
            if !keys.insert(fact.key().to_lowercase()) {
                return Err(format!("Duplicate fact {}", fact.key()));
            }
            rules.push(fact.rule()?);
        }
        for (scene, view) in &self.views {
            if scene.trim().is_empty() || !distinct(&view.columns) {
                return Err(format!("Invalid view {scene}"));
            }
            for (i, a) in view.columns.iter().enumerate() {
                for (j, b) in view.columns.iter().enumerate() {
                    if i == j {
                        continue;
                    }
                    let (right, wrong) = if i < j {
                        ("left", "right")
                    } else {
                        ("right", "left")
                    };
                    let pattern = format!(
                        r"(?i)\b{}\s+(?:(?:is|was|stands|stood|lies|lay|sits|sat)\s+)?(?:to the )?{wrong} of (?:the )?{}\b",
                        regex::escape(a),
                        regex::escape(b)
                    );
                    rules.push(Rule {
                        scene: Some(scene.clone()),
                        pattern: Regex::new(&pattern).map_err(|e| e.to_string())?,
                        message: format!("Expected {a} {right} of {b} in this view"),
                    });
                }
            }
        }
        Ok(rules)
    }

    pub fn check_images(&self, reviews: &Reviews) -> Result<Vec<Finding>, String> {
        let mut findings = vec![];
        for (scene, review) in reviews {
            let view = self
                .views
                .get(scene)
                .ok_or_else(|| format!("Unknown review scene {scene}"))?;
            let mut flag = |message| {
                findings.push(Finding {
                    kind: "image",
                    scene: scene.clone(),
                    sentence: None,
                    section: None,
                    message,
                })
            };
            for (name, point) in &review.points {
                if !view.columns.contains(name) || point.iter().any(|x| !(0.0..=1.0).contains(x)) {
                    return Err(format!(
                        "Invalid landmark or coordinates for {name} in {scene}"
                    ));
                }
            }
            for (i, name) in view.columns.iter().enumerate() {
                match review.points.get(name) {
                    None => flag(format!("No image mark for {name}")),
                    Some([x, _]) if ((*x * 3.) as usize).min(2) != i => {
                        flag(format!("{name} expected in column {}", i + 1))
                    }
                    _ => {}
                }
            }
            for (key, value) in &review.observations {
                let fact = self
                    .facts
                    .iter()
                    .find(|f| f.key() == *key)
                    .ok_or_else(|| format!("Unknown observation {key}"))?;
                if !value.eq_ignore_ascii_case(&fact.value) {
                    flag(format!("{key} appears {value}, expected {}", fact.value))
                }
            }
        }
        Ok(findings)
    }

    pub fn brief(&self) -> String {
        let mut s = format!(
            "Write a story for {}. Use one # heading per view, matching its name exactly. Keep each sentence on one line. Respect these facts throughout.\n",
            self.title
        );
        for f in &self.facts {
            s.push_str(&format!("{} = {}\n", f.key(), f.value))
        }
        for (scene, v) in &self.views {
            s.push_str(&format!("\n# {scene}\nImage prompt\n{} Place these landmarks in separate thirds from left to right: {}. {} Show all landmarks clearly, no text or grid.\n",v.camera,v.columns.join(", "),v.details));
            for f in &self.facts {
                if v.columns.contains(&f.subject) {
                    s.push_str(&format!("{} = {}\n", f.key(), f.value))
                }
            }
        }
        s
    }
}

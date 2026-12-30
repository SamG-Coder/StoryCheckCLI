use super::{Edge, Graph, Target};
use crate::{rhythm::Sentence, world::View};
use regex::Regex;
use std::sync::LazyLock;

// Keep the built-in noun vocabulary conservative. World views extend it at runtime.
const LANDMARKS: &str = "
    fence cottage bridge tower lighthouse boathouse house shed barn gate wall door window
    windows roof arch cabin castle inn fountain statue church building mill windmill dock
    hut tent room stairs courtyard staircase fireplace doorway porch pillar pillars village
    city garden lawn park street road path sign harbour bank banks river stream lake pond
    water tree trees oak oaks shrubbery woods forest field reeds bush bushes hedge hedges
    rock rocks stone boulder sky shore beach cliff cliffs island valley mountains mountain
    hill hills ridge boat cart wagon car truck rope bell table chair bench lamp lantern well";
const COMPOUNDS: &[&str] = &[
    "oak tree",
    "pine tree",
    "rising ground",
    "card-table",
    "bell tower",
    "clock tower",
    "mountain range",
    "front door",
];
const VERBS: &[&str] = &[
    "is",
    "are",
    "was",
    "were",
    "stood",
    "stands",
    "stand",
    "sat",
    "sits",
    "sit",
    "lay",
    "lies",
    "lie",
    "rose",
    "rises",
    "rise",
    "stretched",
    "stretching",
    "floated",
    "floats",
    "hung",
    "hangs",
    "loomed",
    "appeared",
    "grew",
    "ran",
    "rested",
    "resting",
    "standing",
    "situated",
];
const COLOURS: &[&str] = &[
    "red", "green", "blue", "white", "black", "brown", "grey", "gray", "yellow", "golden", "dark",
];
const MATERIALS: &[&str] = &[
    "wooden", "timber", "wood", "stone", "iron", "steel", "brick", "glass", "metal", "marble",
];
static RELATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
    r"\b(?:in the foreground|close by|nearby|at (?:my|our|his|her|their) feet|",
    r"in the middle (?:ground|distance)|in the midground|",
    r"in the (?:far )?distance|in the background|(?:on|across) the horizon|far away|far off|",
    r"on the opposite side of|in front of|behind|before|beyond|beside|next to|near|inside|outside|",
    r"(?:to the )?(?:left|right) of|above|below|under|over)\b"
)).unwrap()
});

fn relation(phrase: &str) -> (&'static str, bool) {
    match phrase {
        "in the foreground" | "close by" | "nearby" => ("near", true),
        p if p.ends_with(" feet") => ("near", true),
        "in the middle ground" | "in the middle distance" | "in the midground" => {
            ("middle distance", true)
        }
        "on the horizon" | "across the horizon" => ("on horizon", true),
        "in the distance"
        | "in the far distance"
        | "in the background"
        | "far away"
        | "far off" => ("far", true),
        "before" | "in front of" => ("in front of", false),
        "behind" => ("behind", false),
        "beyond" => ("beyond", false),
        "on the opposite side of" => ("across", false),
        "near" => ("near", false),
        "inside" => ("inside", false),
        "outside" => ("outside", false),
        "beside" | "next to" => ("beside", false),
        "left of" | "to the left of" => ("left of", false),
        "right of" | "to the right of" => ("right of", false),
        "above" | "over" => ("above", false),
        "below" | "under" => ("below", false),
        _ => unreachable!("relation pattern and labels must agree"),
    }
}

struct Mention {
    name: String,
    modifiers: Vec<String>,
}

fn words(s: &str) -> Vec<&str> {
    s.split(|c: char| !c.is_alphanumeric() && c != '-')
        .filter(|s| !s.is_empty())
        .collect()
}

// Match a noun phrase from its start. Return the unconsumed words for inverted clauses.
fn noun<'a>(tokens: &'a [&'a str], view: Option<&View>) -> Option<(Mention, &'a [&'a str])> {
    let mut rest = tokens;
    while let [first, tail @ ..] = rest {
        if !matches!(*first, "the" | "a" | "an" | "and" | "with" | "there")
            && !VERBS.contains(first)
        {
            break;
        }
        rest = tail;
    }
    let mut modifiers = vec![];
    while let [first, tail @ ..] = rest {
        let matched = view
            .into_iter()
            .flat_map(|v| &v.columns)
            .map(String::as_str)
            .chain(COMPOUNDS.iter().copied())
            .filter(|s| {
                s.split_whitespace().enumerate().all(|(i, word)| {
                    rest.get(i)
                        .is_some_and(|token| token.eq_ignore_ascii_case(word))
                })
            })
            .max_by_key(|s| s.len());
        if let Some(name) = matched {
            let n = name.split_whitespace().count();
            return Some((
                Mention {
                    name: name.to_lowercase(),
                    modifiers,
                },
                &rest[n..],
            ));
        }
        if (COLOURS.contains(first)
            || MATERIALS.contains(first)
            || matches!(
                *first,
                "tall"
                    | "small"
                    | "large"
                    | "old"
                    | "low"
                    | "high"
                    | "distant"
                    | "woody"
                    | "little"
                    | "narrow"
                    | "arched"
                    | "wide"
            ))
            && !tail.is_empty()
        {
            modifiers.push(first.to_string());
            rest = tail;
        } else if LANDMARKS.split_whitespace().any(|s| s == *first) {
            return Some((
                Mention {
                    name: first.to_string(),
                    modifiers,
                },
                tail,
            ));
        } else {
            return None;
        }
    }
    None
}

fn preceding(tokens: &[&str], view: Option<&View>) -> Option<Mention> {
    let end = tokens.len()
        - tokens
            .iter()
            .rev()
            .take_while(|w| VERBS.contains(w))
            .count();
    for start in end.saturating_sub(8)..end {
        if let Some((item, [])) = noun(&tokens[start..end], view) {
            return Some(item);
        }
    }
    None
}

fn remember(graph: &mut Graph, item: Mention, index: usize, recent: &mut Vec<String>) -> String {
    let node = graph.objects.entry(item.name.clone()).or_default();
    if node.sentences.last() != Some(&index) {
        node.sentences.push(index)
    }
    for word in item.modifiers {
        let (values, value) = if MATERIALS.contains(&word.as_str()) {
            (
                &mut node.materials,
                if word == "wooden" {
                    "wood".to_string()
                } else {
                    word
                },
            )
        } else if COLOURS.contains(&word.as_str()) {
            (&mut node.colours, word)
        } else {
            continue;
        };
        if !values.contains(&value) {
            values.push(value)
        }
    }
    recent.retain(|n| n != &item.name);
    recent.insert(0, item.name.clone());
    recent.truncate(4);
    item.name
}

pub(super) fn sentence(
    graph: &mut Graph,
    view: Option<&View>,
    row: &Sentence,
    index: usize,
    recent: &mut Vec<String>,
) {
    let text = row.text.to_lowercase();
    let mut last_subject = None;
    for hit in RELATION.find_iter(&text) {
        let (label, observer) = relation(hit.as_str());
        let prefix = &text[..hit.start()];
        let before = prefix.rsplit([';', ',', '—', ':']).next().unwrap_or("");
        let left = words(before);
        if left
            .iter()
            .any(|s| matches!(*s, "not" | "never" | "no" | "neither" | "if"))
        {
            continue;
        }
        let right = words(&text[hit.end()..]);
        let mut subject = preceding(&left, view);
        if left == ["situated"]
            && let Some((previous, _)) = prefix.rsplit_once(',')
        {
            subject = preceding(&words(previous), view);
        }
        let mut anchor = None;
        let mut tail = right.as_slice();
        let pronoun = !observer && right.first() == Some(&"it");
        if !observer {
            if pronoun {
                tail = &right[1..]
            } else if let Some((item, rest)) = noun(&right, view) {
                anchor = Some(item);
                tail = rest
            } else {
                continue;
            }
        }
        // "Behind the house stood a tree" and "In the foreground, reeds ..."
        if subject.is_none() && (left.is_empty() || left == ["and"]) {
            subject = noun(tail, view).map(|(item, _)| item);
        }
        let name = if let Some(item) = subject {
            remember(graph, item, index, recent)
        } else if left == ["and"] {
            let Some(previous) = last_subject.clone() else {
                continue;
            };
            previous
        } else {
            continue;
        };
        last_subject = Some(name.clone());
        let target = if let Some(item) = anchor {
            if item.name == name {
                continue;
            }
            Target::Object {
                name: remember(graph, item, index, recent),
            }
        } else if pronoun {
            Target::Unresolved {
                word: "it".into(),
                candidates: recent.iter().filter(|s| **s != name).cloned().collect(),
            }
        } else {
            Target::Observer
        };
        graph.edges.push(Edge {
            subject: name,
            relation: label,
            target,
            sentence: index,
            line: row.line,
            evidence: row.text.clone(),
            conflict_with: None,
        });
    }
}

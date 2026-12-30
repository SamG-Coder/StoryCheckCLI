//! Lexical depth cues. A relation between objects has no absolute camera distance.
use regex::Regex;
use serde::Serialize;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Layer {
    Near,
    Middle,
    Far,
    Relative,
}

#[derive(Serialize)]
pub struct Cue {
    pub layer: Layer,
    pub phrase: String,
}

static CUES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
    r"(?i)\b(?:",
    r"(?P<near>in the foreground|close at hand|close by|nearby|at (?:my|our|his|her|their) feet|right beside)",
    r"|(?P<middle>in the middle (?:ground|distance)|in the midground|halfway across)",
    r"|(?P<far>in the distance|in the background|on the horizon|far away|far off|in the far distance|distant hills|distant mountains)",
    r"|(?:behind the|beyond the|in front of(?: the)?|across the|beside the|near the) (?P<anchor>[\p{L}’'-]+)|at a distance",
    r")\b"
)).expect("valid depth grammar")
});

pub fn extract(text: &str) -> Vec<Cue> {
    CUES.captures_iter(text)
        .filter(|m| {
            // Common abstract complements of spatial prepositions.
            m.name("anchor").is_none_or(|a| {
                !matches!(
                    a.as_str().to_lowercase().as_str(),
                    "truth"
                        | "reach"
                        | "necessity"
                        | "limits"
                        | "hour"
                        | "words"
                        | "scope"
                        | "possibility"
                        | "point"
                        | "question"
                        | "bounds"
                )
            })
        })
        .map(|m| {
            let layer = if m.name("near").is_some() {
                Layer::Near
            } else if m.name("middle").is_some() {
                Layer::Middle
            } else if m.name("far").is_some() {
                Layer::Far
            } else {
                Layer::Relative
            };
            Cue {
                layer,
                phrase: m[0].to_owned(),
            }
        })
        .collect()
}

#[test]
fn preserves_distinct_layers_and_unknowns() {
    let cues = extract(
        "In the foreground, a cart. Beyond the cart, in the middle distance, a tree. Hills on the horizon.",
    );
    assert_eq!(
        cues.iter().map(|c| c.layer).collect::<Vec<_>>(),
        [Layer::Near, Layer::Relative, Layer::Middle, Layer::Far]
    );
    assert!(extract("A door opened.").is_empty());
    assert!(extract("Near the truth, beyond the reach of reason.").is_empty());
    assert_eq!(extract("Behind the house.")[0].phrase, "Behind the house");
}

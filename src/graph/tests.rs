use super::*;

fn graph(text: &str) -> Graph {
    Graph::extract(&crate::rhythm::sentences(1, text), None)
}

#[test]
fn ambiguous_reference_keeps_both_candidates() {
    let g = graph(
        "A wooden fence stood before the cottage, with an oak tree behind it and mountains stretching across the horizon.",
    );
    assert_eq!(g.objects.len(), 4);
    assert_eq!(g.objects["fence"].materials, ["wood"]);
    assert_eq!(g.edges.len(), 3);
    assert_eq!(g.edges[0].relation, "in front of");
    let Target::Unresolved { candidates, .. } = &g.edges[1].target else {
        panic!("must preserve uncertainty")
    };
    assert_eq!(candidates, &["cottage", "fence"]);
    assert_eq!(g.edges[2].subject, "mountains");
    assert_eq!(g.edges[2].relation, "on horizon");
}

#[test]
fn inversion_and_depth_keep_their_subject() {
    let g = graph(
        "Behind the tower, a ridge caught the light. In the foreground, reeds brushed the ground. A white boat floated in the middle distance.",
    );
    assert_eq!(g.edges[0].subject, "ridge");
    assert_eq!(g.edges[0].target.label(), "tower");
    assert_eq!(g.edges[1].subject, "reeds");
    assert_eq!(g.edges[2].relation, "middle distance");
    assert_eq!(g.objects["boat"].colours, ["white"]);
}

#[test]
fn inverse_is_consistent_but_reversal_is_flagged() {
    let g = graph(
        "A barn stood behind the shed. The shed stood in front of the barn. The shed stood behind the barn.",
    );
    assert_eq!(g.edges[1].conflict_with, None);
    assert_eq!(g.edges[2].conflict_with, Some(1));
}

#[test]
fn no_cross_scene_binding_or_negated_edges() {
    let g = graph("A tree was not behind the house. The shed stood behind it.");
    assert_eq!(g.edges.len(), 1);
    assert!(
        matches!(&g.edges[0].target, Target::Unresolved{candidates,..} if candidates.is_empty())
    );
}

#[test]
fn view_vocabulary_is_not_assumed_to_be_visible() {
    let view = View {
        columns: ["signal box".into(), "platform".into(), "marker".into()],
        details: String::new(),
        camera: String::new(),
    };
    let rows = crate::rhythm::sentences(9, "The signal box stood left of the platform.");
    let g = Graph::extract(&rows, Some(&view));
    assert_eq!(g.edges[0].subject, "signal box");
    assert_eq!(g.edges[0].line, 9);
    assert!(!g.objects.contains_key("marker"));
}

#[test]
fn repeated_scene_names_have_independent_layouts() {
    let world = serde_json::from_str(r#"{"title":"A & B"}"#).unwrap();
    let report=crate::analyze(world,"# Yard\nThe barn is behind the shed.\n# Yard\nThe shed is behind the barn. The barn is behind the shed.",Default::default()).unwrap();
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].section, Some(2));
    assert_eq!(report.findings[0].sentence, Some(2));
    assert!(super::svg::render(&report).contains("A &amp; B"));
}

use super::*;
fn sample(story: &str) -> Report {
    analyze(
        serde_json::from_str(r#"{"title":"Test","facts":[{"subject":"gate","property":"material","value":"iron","alternatives":["wood"]},{"subject":"Jo","property":"eyes","value":"grey","alternatives":["green"]}],"views":{"Yard":{"camera":"","columns":["wall","gate","shed"],"details":""}}}"#).unwrap(),
        story,
        Reviews::new(),
    )
    .unwrap()
}
#[test]
fn example_and_revision() {
    let draft = "# Yard\nThe gate was made of wood. The shed is left of the gate. Jo's eyes were green. One, two, three.";
    let report = sample(draft);
    assert_eq!(
        report.findings.iter().map(|f| f.kind).collect::<Vec<_>>(),
        ["fact", "space", "fact"]
    );
    assert_eq!(report.scenes[0].rhythm.triples, 1);
    let revised = draft
        .replace("wood", "iron")
        .replace("left of", "right of")
        .replace("green", "grey");
    assert!(sample(&revised).findings.is_empty());
}
#[test]
fn views_are_scoped() {
    let report = sample(
        "# Elsewhere\nThe gate stood right of the shed.\n# Yard\nThe gate stood right of the shed.",
    );
    assert_eq!(report.findings.len(), 2);
    assert_eq!(report.findings[0].kind, "coverage");
    assert_eq!(report.findings[1].kind, "space");
}
#[test]
fn displaced_and_missing_landmarks() {
    let world = sample("Test").world;
    let mut reviews: Reviews =
        serde_json::from_str(r#"{"Yard":{"image":"","points":{"wall":[0.1,0.5],"gate":[0.5,0.5],"shed":[0.9,0.5]},"observations":{"gate.material":"iron"}}}"#).unwrap();
    assert!(world.check_images(&reviews).unwrap().is_empty());
    let r = reviews.get_mut("Yard").unwrap();
    r.points.remove("gate");
    r.points.insert("wall".into(), [0.9, 0.3]);
    r.observations.insert("gate.material".into(), "wood".into());
    assert_eq!(world.check_images(&reviews).unwrap().len(), 3);
}
#[test]
fn html_escapes_prose() {
    let page = render(
        &sample("</script><script>alert(1)</script>"),
        Path::new("."),
    )
    .unwrap();
    assert_eq!(page.matches("</script>").count(), 1);
}

#[test]
fn wrapped_dialogue_keeps_titles_and_line_numbers() {
    let rows = rhythm::sentences(5, "“Dr. Smith\npaid 2.50!”\nMrs. Lee agreed.");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].text, "“Dr. Smith paid 2.50!”");
    assert_eq!(rows[1].line, 7);
}
#[test]
fn fact_can_span_wrapped_lines() {
    let report = sample("# Yard\nThe gate was made\nof wood.\n# Yard\nThe gate was made of iron.");
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].section, Some(1));
}

#[test]
fn windows_stop_at_scene_boundaries() {
    let report = sample(&format!(
        "# Yard\n{}\n# Yard\n{}",
        "Word. ".repeat(16),
        "Word. ".repeat(14)
    ));
    assert_eq!(report.scenes[0].rhythm.windows_15, vec![0., 0.]);
    assert!(report.scenes[1].rhythm.windows_15.is_empty());
}

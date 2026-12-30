//! Draw an edge list with repeated nodes so evidence stays beside each relationship.
use super::{Report, Target};
use std::fmt::Write;

fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn fit(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return xml(text);
    }
    xml(&text.chars().take(limit - 1).collect::<String>()) + "…"
}

pub(super) fn render(report: &Report) -> String {
    let height = 140
        + report
            .scenes
            .iter()
            .map(|s| 70 + s.graph.edges.len() * 94)
            .sum::<usize>();
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1120" height="{height}" viewBox="0 0 1120 {height}">
<rect width="100%" height="100%" fill="#f7f6ef"/>
<g font-family="Segoe UI, sans-serif" fill="#183c3b">
<rect width="1120" height="108" fill="#123b3c"/>
<text x="36" y="32" font-size="13" letter-spacing="2" fill="#9cdbcf">STORYCHECKCLI   /   SCENE GRAPH</text>
<text x="36" y="78" font-size="32" fill="#fff">{}</text>
<text x="1080" y="75" text-anchor="end" font-size="14" fill="#cef1e9">Arrows read left to right · Hover for evidence</text>"##,
        fit(&report.world.title, 34)
    );
    let mut y = 120;
    for (i, scene) in report.scenes.iter().enumerate() {
        let graph = &scene.graph;
        write!(svg,r##"<g transform="translate(36 {y})"><text y="39" font-size="23" font-weight="600">{:02}  /  {}</text><text x="1044" y="39" text-anchor="end" font-size="15">{} objects · {} relationships</text></g>"##,i+1,fit(&scene.name,48),graph.objects.len(),graph.edges.len()).unwrap();
        y += 70;
        for e in &graph.edges {
            let (ink, fill, status) = if let Some(previous) = e.conflict_with {
                ("#a9361a", "#ffe0d6", format!("Conflicts with S{previous}"))
            } else if matches!(e.target, Target::Unresolved { .. }) {
                ("#925110", "#ffedc7", "Unresolved".to_string())
            } else {
                ("#145951", "#ddf0e9", "Explicit".to_string())
            };
            let label = |name: &str| {
                let Some(node) = graph.objects.get(name) else {
                    return name.to_owned();
                };
                node.colours
                    .iter()
                    .chain(node.materials.iter())
                    .map(String::as_str)
                    .chain([name])
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            let subject = label(&e.subject);
            let target = match &e.target {
                Target::Object { name } => label(name),
                _ => e.target.label(),
            };
            write!(
                svg,
                r##"<g transform="translate(36 {y})">
<title>{} → {} → {} · {}</title>
<rect width="288" height="43" rx="7" fill="#153f40"/>
<text x="144" y="27" text-anchor="middle" font-size="17" fill="white">{}</text>
<path d="M288 26 H542 l-7 -5 m7 5 l-7 5" fill="none" stroke="{ink}" stroke-width="2"/>
<text x="416" y="18" font-size="15" text-anchor="middle" fill="{ink}">{}</text>
<rect x="547" width="306" height="43" rx="7" fill="{fill}"/>
<text x="700" y="27" text-anchor="middle" font-size="17" fill="{ink}">{}</text>
<text x="1044" y="27" text-anchor="end" font-size="15" fill="{ink}">{status}</text>
<text y="68" font-size="14" fill="#466561">L{} · S{}   {}</text></g>"##,
                xml(&subject),
                e.relation,
                xml(&target),
                xml(&e.evidence),
                fit(&subject, 25),
                e.relation,
                fit(&target, 28),
                e.line,
                e.sentence,
                fit(&e.evidence, 121)
            )
            .unwrap();
            y += 94;
        }
    }
    svg.push_str("</g></svg>");
    svg
}

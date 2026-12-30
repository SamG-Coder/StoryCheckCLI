mod audit;
mod compare;
mod depth;
mod graph;
mod heatmap;
mod projection;
mod rhythm;
mod world;
use base64::{Engine, engine::general_purpose::STANDARD};
use rhythm::{Rhythm, Sentence};
use serde::{Serialize, de::DeserializeOwned};
use std::{env, error::Error, fs, path::Path};
use world::{Finding, Reviews, World};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const HELP: &str = "StoryCheckCLI\n  storycheck audit PLAN.json OUTPUT_DIR\n  storycheck segment MODEL.onnx OUTPUT_DIR IMAGE...\n  storycheck compare REVIEW.json OUTPUT_DIR\n  storycheck estimate MODEL.onnx OUTPUT_DIR [--fast] IMAGE...\n  storycheck maps STORY.md OUTPUT_DIR\n  storycheck graph STORY.md OUTPUT_DIR\n  storycheck depth STORY.md OUTPUT_DIR [--strict]\n  storycheck brief WORLD.json\n  storycheck check WORLD.json STORY.md OUTPUT_DIR [REVIEW.json] [--strict]\nUse # Scene headings to select named camera views. Strict mode exits 1 for findings, errors exit 2.";

#[derive(Serialize)]
struct Scene {
    graph: graph::Graph,
    name: String,
    rows: Vec<Sentence>,
    rhythm: Rhythm,
}
#[derive(Serialize)]
struct Report {
    world: World,
    scenes: Vec<Scene>,
    findings: Vec<Finding>,
    reviews: Reviews,
}

fn analyze(world: World, story: &str, reviews: Reviews) -> Result<Report> {
    process(world, story, reviews, true)
}

fn process(world: World, story: &str, reviews: Reviews, extract_layout: bool) -> Result<Report> {
    let rules = world.rules()?;
    let mut findings = world.check_images(&reviews)?;
    let mut sections: Vec<(String, Vec<Sentence>)> = vec![];
    let mut lines = story.lines().enumerate().peekable();
    while let Some((i, raw)) = lines.next() {
        let line = raw.trim();
        if let Some(name) = line.strip_prefix("# ") {
            sections.push((name.trim().to_owned(), vec![]));
        } else if !line.is_empty() {
            if sections.is_empty() {
                sections.push(("Story".into(), vec![]))
            }
            let mut paragraph = line.to_owned();
            while let Some(&(_, next)) = lines.peek() {
                let next = next.trim();
                if next.is_empty() || next.starts_with("# ") {
                    break;
                }
                paragraph.push('\n');
                paragraph.push_str(next);
                lines.next();
            }
            sections
                .last_mut()
                .unwrap()
                .1
                .extend(rhythm::sentences(i + 1, &paragraph));
        }
    }
    let mut scenes = vec![];
    for (name, mut rows) in sections {
        if rows.is_empty() {
            return Err(format!("Empty scene {name}").into());
        }
        if !world.views.is_empty() && !world.views.contains_key(&name) {
            findings.push(Finding {
                kind: "coverage",
                scene: name.clone(),
                sentence: None,
                section: Some(scenes.len() + 1),
                message: "No matching camera view. Spatial checks skipped.".into(),
            });
        }
        for (i, row) in rows.iter().enumerate() {
            for rule in &rules {
                if rule.scene.as_ref().is_some_and(|s| s != &name) {
                    continue;
                }
                for hit in rule.pattern.find_iter(&row.text) {
                    findings.push(Finding {
                        kind: if rule.scene.is_some() {
                            "space"
                        } else {
                            "fact"
                        },
                        scene: name.clone(),
                        sentence: Some(i + 1),
                        section: Some(scenes.len() + 1),
                        message: format!(
                            "Line {} · “{}” · {}",
                            row.line,
                            hit.as_str(),
                            rule.message
                        ),
                    });
                }
            }
        }
        let graph = if extract_layout {
            graph::Graph::extract(&rows, world.views.get(&name))
        } else {
            graph::Graph::default()
        };
        for edge in &graph.edges {
            if let Some(previous) = edge.conflict_with {
                findings.push(Finding {
                    kind: "layout",
                    scene: name.clone(),
                    section: Some(scenes.len() + 1),
                    sentence: Some(edge.sentence),
                    message: format!(
                        "Line {} · {} {} {} conflicts with sentence {}",
                        edge.line,
                        edge.subject,
                        edge.relation,
                        edge.target.label(),
                        previous
                    ),
                });
            }
        }
        scenes.push(Scene {
            graph,
            name,
            rhythm: rhythm::analyze(&mut rows),
            rows,
        });
    }
    if scenes.is_empty() {
        return Err("Story contains no prose".into());
    }
    Ok(Report {
        world,
        scenes,
        findings,
        reviews,
    })
}

fn read_json<T: DeserializeOwned>(path: &str) -> Result<T> {
    let data = fs::read_to_string(path)?;
    Ok(serde_json::from_str(data.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("{path}: {e}"))?)
}

fn render(report: &Report, base: &Path) -> Result<String> {
    let mut data = serde_json::to_value(report)?;
    for (scene, review) in &report.reviews {
        let path = base.join(&review.image);
        let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mime = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            "png"
        } else if bytes.starts_with(&[255, 216, 255]) {
            "jpeg"
        } else {
            return Err("Expected PNG or JPEG".into());
        };
        data["reviews"][scene]["image"] =
            format!("data:image/{mime};base64,{}", STANDARD.encode(bytes)).into();
    }
    Ok(include_str!("report.html").replace(
        "__DATA__",
        &serde_json::to_string(&data)?.replace('<', "\\u003c"),
    ))
}

fn run() -> Result<bool> {
    let mut args: Vec<_> = env::args().skip(1).collect();
    let strict = args.last().is_some_and(|a| a == "--strict");
    if strict {
        args.pop();
    }
    match args.as_slice() {
        [cmd, plan, out] if cmd == "audit" => audit::run(plan, out)?,
        #[cfg(feature = "ort")]
        [cmd, model, out, paths @ ..] if cmd == "segment" && !paths.is_empty() => {
            audit::segment::run(model, out, paths)?
        }
        [cmd, file, out] if cmd == "compare" => compare::run(file, out)?,
        [cmd, model, out, paths @ ..] if cmd == "estimate" && !paths.is_empty() => {
            compare::estimate(model, out, paths)?
        }
        [] => println!("{HELP}"),
        [arg] if arg == "--help" || arg == "-h" => println!("{HELP}"),
        [cmd, story, out] if matches!(cmd.as_str(), "maps" | "graph" | "depth") => {
            let title = Path::new(story)
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let world = World {
                title,
                facts: vec![],
                views: Default::default(),
            };
            let prose = fs::read_to_string(story)?;
            let report = process(
                world,
                prose.trim_start_matches('\u{feff}'),
                Reviews::new(),
                cmd != "maps",
            )?;
            fs::create_dir_all(out)?;
            if cmd == "depth" {
                let conflicts = projection::write(&report, Path::new(out))?;
                return Ok(strict && conflicts);
            }
            if cmd == "graph" {
                graph::write(&report, Path::new(out))?;
                let edges = report.scenes.iter().flat_map(|s| &s.graph.edges);
                let unresolved = edges
                    .clone()
                    .filter(|e| matches!(e.target, graph::Target::Unresolved { .. }))
                    .count();
                println!(
                    "{} scenes · {} relationships · {unresolved} unresolved · conflicts {} · {out}/graph.svg · {out}/graph.json",
                    report.scenes.len(),
                    edges.count(),
                    report.findings.len()
                );
                return Ok(strict && !report.findings.is_empty());
            }
            heatmap::write_maps(&report, Path::new(out))?;
            println!(
                "{} scenes · {out}/heatmap.svg · {out}/depth.svg",
                report.scenes.len()
            );
        }
        [cmd, file] if cmd == "brief" => {
            let world: World = read_json(file)?;
            world.rules()?;
            print!("{}", world.brief())
        }
        [cmd, file, story, out, rest @ ..] if cmd == "check" && rest.len() <= 1 => {
            let (reviews, base) = match rest.first() {
                Some(path) => (read_json(path)?, Path::new(path).parent().unwrap()),
                None => (Reviews::new(), Path::new(".")),
            };
            let prose = fs::read_to_string(story)?;
            let report = analyze(
                read_json(file)?,
                prose.trim_start_matches('\u{feff}'),
                reviews,
            )?;
            let html = render(&report, base)?;
            let dir = Path::new(out);
            fs::create_dir_all(dir)?;
            graph::write(&report, dir)?;
            heatmap::write_maps(&report, dir)?;
            fs::write(
                dir.join("report.json"),
                serde_json::to_string_pretty(&report)?,
            )?;
            fs::write(dir.join("report.html"), html)?;
            fs::write(dir.join("brief.txt"), report.world.brief())?;
            for scene in &report.scenes {
                let score = scene
                    .rhythm
                    .cycles
                    .get(2)
                    .map_or("needs 12 sentences".into(), |s| format!("{:.1}%", 100. * s));
                println!(
                    "{} · {} sentences · three-cycle fit {} · {} triples",
                    scene.name,
                    scene.rows.len(),
                    score,
                    scene.rhythm.triples
                )
            }
            for f in &report.findings {
                println!("[{}] {} · {}", f.kind, f.scene, f.message)
            }
            println!(
                "{} findings · {}",
                report.findings.len(),
                dir.join("report.html").display()
            );
            return Ok(strict && !report.findings.is_empty());
        }
        _ => return Err(HELP.into()),
    }
    Ok(false)
}
fn main() {
    match run() {
        Err(e) => {
            eprintln!("storycheck: {e}");
            std::process::exit(2)
        }
        Ok(true) => std::process::exit(1),
        Ok(false) => {}
    }
}

#[cfg(test)]
mod tests;

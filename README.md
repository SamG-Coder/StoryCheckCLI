# StoryCheckCLI

A local Rust prototype for inspecting prose rhythm and continuity against a fictional world.

## Quick visual maps

Build with `cargo build --release --locked`. Run `./target/release/storycheck.exe maps story.md out` to generate two standalone SVG files without a world sheet or browser. Open them in a browser for tooltips. Use a line starting with `# ` for each scene or chapter.

- **heatmap.svg** shows mean words per sentence on a fixed scale. Each row is one scene. Read left to right. Longer scenes group adjacent sentences into 48 bins. Hover for the sentence range and starting line.
- **depth.svg** shows four bands per row. Orange marks near cues, gold marks middle distance, blue marks far cues and purple marks relative positions. Grey means no recognised phrase. Hover to see the matched words and sentence numbers.

Depth here describes language across the story. A phrase like “on the horizon” suggests a far layer. “Behind the” places one thing relative to another without specifying distance from the viewer. This English phrase list can miss paraphrases or match figurative language. It cannot infer metric distances or pixel geometry. The full report includes the matched phrases in each sentence's optional `depth` array.

## Spatial scene graph

Run `./target/release/storycheck.exe graph story.md out` for a standalone diagram and machine-readable graph. Add `--strict` to exit 1 when two named objects have directly conflicting positions. An unresolved reference alone does not fail the run. The full `check` command also writes these files and links relationships to sentences in the HTML report.

- **graph.svg** shows one arrow per statement, with the supporting sentence underneath. Amber marks unresolved references and red marks conflicts. Read each row from subject to target. The diagram shows relationships, not physical scale.
- **graph.json** contains an array of sections in reading order. Each graph has objects keyed by lower-case name, with material and colour mentions, and edges with one-based sentence numbers, sentence starting lines and evidence. Targets are named objects, the observer or unresolved references. Candidate names for “it” come from recent objects in the same scene. They are suggestions, never automatic bindings.

Use a separate `# ` heading for every change of viewpoint or arrangement. Each section gets a fresh graph, even if the heading repeats. The parser handles a limited English vocabulary of landmarks, simple descriptive modifiers and common positional phrases. In full reviews the view's column names extend the vocabulary. The view alone never creates an edge.

The checker recognises direct reversals on the left/right, above/below and front/back axes. “A behind B” agrees with “B in front of A”. Movement, indirect cycles, separate objects sharing a name, dialogue and complex clauses can lead to missed or incorrect findings. Inspect the evidence before editing. A sparse graph can mean limited language coverage.

## Full review

Use stable Rust with edition 2024 support. Create a UTF-8 world.json containing `{"title":"Draft"}` and save your prose in story.md. From the project directory in PowerShell run

    cargo build --release --locked
    ./target/release/storycheck.exe brief world.json
    ./target/release/storycheck.exe check world.json story.md out

Open out/report.html in a browser. The interactive file includes the draft and any images and works offline. The CLI also writes both SVG maps, out/report.json for automated review and out/brief.txt for generation. Use a dedicated output folder since these files are overwritten on each run.

Append --strict to check to exit 1 for any finding. Otherwise successful checks exit 0. Input or execution errors exit 2. Rhythm metrics never fail a draft.

## Write a world and generate a draft

1. Edit world.json. The optional `facts` array contains objects with keys `subject`, `property`, `value` and `alternatives`. Each fact supplies a subject, property, preferred value and a nonempty set of conflicting alternatives. Facts apply across the entire story. A minimal rhythm-only world is `{"title":"Draft"}`.
2. In the optional `views` object, key each view by scene name with fields `camera`, `details` and `columns`. For each fixed camera, supply a view name, camera description, details and exactly three distinct landmark names in left-to-right order. Create another named view for a reverse shot. Camera and details are prompt text. Only declared columns and facts are checked.
3. Give the output of brief to a writing model. Save the returned prose as UTF-8 with a single # heading for each scene, for example `# Marsh`. Names match exactly. Unheaded prose uses Story. Separate paragraphs with a blank line. Wrapped lines within a paragraph are joined.
4. Run check with the world, draft and output directory. Omit the review argument for text alone. The CLI itself makes no model calls.
5. Use the image prompt for a view with Image Gen. You can add the corresponding passage to test how it renders. Inspect the result before accepting it as a visual reference. Keep the original world sheet independent so a rendering error stays visible.
6. Create review.json keyed by view name. Each entry takes an `image` path, a `points` object keyed by landmark name and optional `observations`. The PNG or JPEG path is relative to the review file. Each point is [x,y] from the upper left divided by image width and height. Mark each landmark near its centre. Omit marks for missing objects. Optional observations use exact subject.property keys. Supply the review as the fourth check argument. Repeat the review when an image changes. The CLI validates annotations and embeds the image. It does not extract features from pixels.

## Reading the signals

- Multi-scene reports include a chapter map and links to the five strongest non-overlapping 15-sentence passages. The JSON windows_15 array stores the three-cycle score starting at each possible sentence within a scene. Extreme scores become more likely as you search more passages.

- The plot uses words per sentence, with thirds by sentence index. Each scene has its own vertical scale. The heatmap uses that scene's maximum word count. Click a cell to jump to the sentence. L identifies the source line.
- For k full cycles over a scene, the score is the fraction of mean-centred word-count energy captured by sine and cosine at k. Both phases let the peak occur anywhere. The report samples 1 through 6 cycles when there are at least four sentences per cycle. Flat signals score zero. This measures periodicity, with no threshold for quality or authorship. Compare multiple drafts against human examples of similar length and genre.
- Diamonds mark exactly three nonempty groups split on commas, semicolons or em dashes. Lists can trigger this too. Sentence splitting uses periods, question marks, exclamation marks and paragraph endings. Common titles and decimals are handled, but abbreviations and dialogue can still distort results.
- English patterns include “Mara’s eyes were green”, “the timber bridge”, “the bridge was made of timber” and “the bridge stood right of the boathouse”. Matching ignores case. Unlisted values, synonyms, indirect descriptions and pronouns can slip through. Quotes, negation, ambiguous adjectives and changes over time can cause false alarms. Check each flagged sentence. Zero findings only means the configured checks found no conflicts.
- The image grid tests horizontal thirds. Vertical coordinates control marker placement. Depth, visibility behind objects, world geometry and real-world factual accuracy remain outside the prototype.

## Development

    cargo fmt --check
    cargo test --locked
    cargo clippy --all-targets --locked -- -D warnings

src/main.rs handles command arguments, scene assembly and file output. src/rhythm.rs owns segmentation and signal analysis. src/depth.rs recognises depth cues. src/heatmap.rs writes the SVG maps. src/world.rs owns the world schema, rule compilation, prompts and image review. src/report.html renders the embedded report. src/tests.rs checks continuity and error cases.

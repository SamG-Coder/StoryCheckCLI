# StoryCheckCLI

A local Rust prototype for inspecting prose rhythm and continuity against a fictional world.

## Run

Use stable Rust with edition 2024 support. Create a UTF-8 world.json containing `{"title":"Draft"}` and save your prose in story.md. From the project directory in PowerShell run

    cargo build --release --locked
    ./target/release/storycheck.exe brief world.json
    ./target/release/storycheck.exe check world.json story.md out

Open out/report.html in a browser. The interactive file includes the draft and any images and works offline. The CLI also writes out/report.json for automated review and out/brief.txt for generation. Use a dedicated output folder since these three names are overwritten on each run.

Append --strict to check to exit 1 for any finding. Otherwise successful checks exit 0. Input or execution errors exit 2. Rhythm metrics never fail a draft.

## Write a world and generate a draft

1. Edit world.json. The optional `facts` array contains objects with keys `subject`, `property`, `value` and `alternatives`. Each fact supplies a subject, property, preferred value and a nonempty set of conflicting alternatives. Facts apply across the entire story. A minimal rhythm-only world is `{"title":"Draft"}`.
2. In the optional `views` object, key each view by scene name with fields `camera`, `details` and `columns`. For each fixed camera, supply a view name, camera description, details and exactly three distinct landmark names in left-to-right order. Create another named view for a reverse shot. Camera and details are prompt text. Only declared columns and facts are checked.
3. Give the output of brief to a writing model. Save the returned prose as UTF-8 with a single # heading for each scene, for example `# Marsh`. Names match exactly. Unheaded prose uses Story. Keep sentences on one physical line. A paragraph can contain many sentences.
4. Run check with the world, draft and output directory. Omit the review argument for text alone. The CLI itself makes no model calls.
5. Use the image prompt for a view with Image Gen. You can add the corresponding passage to test how it renders. Inspect the result before accepting it as a visual reference. Keep the original world sheet independent so a rendering error stays visible.
6. Create review.json keyed by view name. Each entry takes an `image` path, a `points` object keyed by landmark name and optional `observations`. The PNG or JPEG path is relative to the review file. Each point is [x,y] from the upper left divided by image width and height. Mark each landmark near its centre. Omit marks for missing objects. Optional observations use exact subject.property keys. Supply the review as the fourth check argument. Repeat the review when an image changes. The CLI validates annotations and embeds the image. It does not extract features from pixels.

## Reading the signals

- The plot uses words per sentence, with thirds by sentence index. Each scene has its own vertical scale. The heatmap uses that scene's maximum word count. Click a cell to jump to the sentence. L identifies the source line.
- For k full cycles over a scene, the score is the fraction of mean-centred word-count energy captured by sine and cosine at k. Both phases let the peak occur anywhere. The report samples 1 through 6 cycles when there are at least four sentences per cycle. Flat signals score zero. This measures periodicity, with no threshold for quality or authorship. Compare multiple drafts against human examples of similar length and genre.
- Diamonds mark exactly three nonempty groups split on commas, semicolons or em dashes. Lists can trigger this too. Sentence splitting uses periods, question marks, exclamation marks and line endings. Abbreviations and wrapped lines can distort results.
- English patterns include “Mara’s eyes were green”, “the timber bridge”, “the bridge was made of timber” and “the bridge stood right of the boathouse”. Matching ignores case. Unlisted values, synonyms, indirect descriptions and pronouns can slip through. Quotes, negation, ambiguous adjectives and changes over time can cause false alarms. Check each flagged sentence. Zero findings only means the configured checks found no conflicts.
- The image grid tests horizontal thirds. Vertical coordinates control marker placement. Depth, visibility behind objects, world geometry and real-world factual accuracy remain outside the prototype.

## Development

    cargo fmt --check
    cargo test --locked
    cargo clippy --all-targets --locked -- -D warnings

src/main.rs handles command arguments, scene assembly and file output. src/rhythm.rs owns segmentation and signal analysis. src/world.rs owns the world schema, rule compilation, prompts and image review. src/report.html renders the embedded report. src/tests.rs checks continuity and error cases.


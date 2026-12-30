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

## Render depth images from prose

Run `./target/release/storycheck.exe depth story.md out` and open `out/index.html`. Keep the numbered scene folders beside the viewer. Use a dedicated output folder. A rerun replaces current outputs but leaves older unused scene folders untouched. The viewer and `projection.json` list only the current run. Sections without recognised relationships have no raster output.

This command takes story text alone. Use explicit subjects and anchors, with a separate `# ` heading for each fixed view. The scene graph supplies named objects, source sentences and relative ordering. The renderer chooses a plausible layout, then draws procedural silhouettes into a 960 × 540 software depth buffer. Nearer surfaces win overlapping pixels. No image input, API, model or GPU is required.

| File per scene | Encoding and use |
| --- | --- |
| depth.png | 16-bit grayscale. Zero means unknown. For positive samples, normalised distance is `1 - (sample - 1) / 65534`. White is near. |
| ids.png | 16-bit grayscale. Each visible pixel contains the integer object ID from projection.json. Zero is unassigned. Read raw samples without colour conversion. |
| preview.png | 8-bit display image. A ground gradient fills gaps below the horizon for orientation. |
| unknown.png | White wherever the raw buffer has no assigned object. |
| confidence.png | Categorical depth evidence. 0 unassigned, 16 conflict, 40 unresolved, 64 default, 144 relative, 224 observer cue. These are not probabilities. |
| conflicts.png | White in the projected footprints of incompatible groups, including occluded portions. |

The manifest records normalised anchors measured from the top left, base depth (0 near to 1 far), shape choice, visible pixel counts, source evidence and conflicts. Foreground, middle distance, far distance and horizon constrain depth to 0.06–0.24, 0.34–0.62, 0.72–0.97 and 0.84–0.97 respectively. These are design choices. Object sizes, forms, horizontal positions and surface variations are estimates. A boat may have a sail and a tower may resemble a lighthouse. Unsupported forms use boxes.

The solver orders anchors on each axis, reducing the preferred separation when needed. It handles front/behind, beyond, left/right and above/below. Other relationships stay in the evidence. Unresolved references never create an ordering constraint. For cycles or incompatible bounds, affected groups fall back to illustrative placements. Append `--strict` to exit 1 for such conflicts after writing the files. Inspect masks and source evidence before treating the projection as a reference.

The Rust modules in `src/projection/` separate ordering (`solve.rs`), z-buffer drawing (`raster.rs`), geometry (`shapes.rs`) and PNG encoding (`export.rs`). The existing `maps` and `check` commands keep their text-based depth charts and skip raster rendering.

## Compare generated images with the projected depth

Generate a wide image from each scene's prose separately. Keep framing close to 16:9. For an independent comparison, withhold the Stage B render from the generator. StoryCheckCLI runs depth inference locally and does not call an image generator.

The optional `ort` feature uses the FP32 [Depth Anything V2 Small ONNX export](https://huggingface.co/onnx-community/depth-anything-v2-small/blob/4472b7362082ad9968fee890ca0f1e5aca36b93d/onnx/model.onnx). Provide that model and an absolute path to a trusted [ONNX Runtime](https://onnxruntime.ai/) CPU library (tested with 1.23). The normal build can compare precomputed 16-bit maps without loading a runtime.

    cargo build --locked --release --features ort
    $env:ORT_DYLIB_PATH = 'C:\path\to\onnxruntime.dll'
    ./target/release/storycheck.exe depth story.md projected
    ./target/release/storycheck.exe estimate model.onnx inferred frame.png
    ./target/release/storycheck.exe compare review.json comparison

Pass multiple PNG or JPEG files with distinct stems to reuse one session. For quicker iterations place `--fast` before the first filename. On 16:9 frames it uses 518 × 294 instead of 924 × 518. Both sizes preserve complete 14-pixel model patches. Small objects may lose detail. Each output is a per-image relative proximity PNG, with larger samples closer and zero reserved for missing data.

Create review.json as a list of views. Paths below are relative to the review file. Use the one-based section in projection.json and exact object names. Optional points are manually reviewed [x,y] positions normalised to the image from the top left. Mark an interior pixel on each visible object and omit objects you cannot identify.

~~~json
[
  {
    "projection": "projected/projection.json",
    "section": 1,
    "image": "frame.png",
    "depth": "inferred/frame.depth.png",
    "points": {"tree": [0.32, 0.47]}
  }
]
~~~

Use a dedicated output folder separate from the inputs. Open comparison/index.html with its review folders alongside it. The viewer copies the source image and both raw maps and adds a signed rank difference PNG. The shadow lift affects display only. Numerical results are in comparison.json.

- Landmark scoring uses the median nonzero proximity in a 5 × 5 patch. Pairs with projected distance separation below 0.01 are skipped. Observed differences below 0.01 are uncertain. Conflicting, default, unresolved and unmarked objects are excluded. Pairs compare Stage B estimates, including inferred orderings. The CLI does not identify objects or certify absence.
- Pixel scoring resizes the observed map to the projection grid without registering objects. It compares equal frame coordinates using Spearman correlation with tied midranks and reports mean absolute rank gap. Only nonzero samples with Stage B confidence at least 144 count. The row baseline predicts nearer pixels towards the bottom on the same mask. A high correlation may reflect shared framing alone. Zero coverage or constant ranks cannot yield a correlation.
- Orange means nearer in the image-derived ranking and blue means farther. Colour saturates at half the rank range. Dark pixels are excluded. Aspect ratios must agree within 3%. No result measures physical distance.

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

## Stage D · Page continuity

Build with `cargo build --release --features ort` and set ORT_DYLIB_PATH as for Stage C. Use a trusted YOLOv8n-seg COCO ONNX export with 640-square RGB input and raw boxes [1,116,N] followed by mask prototypes [1,32,160,160]. Models are supplied separately. Check their licence before use.

    storycheck segment segment.onnx work work/1.png work/2.png
    storycheck estimate depth.onnx work --fast work/1.png work/2.png
    storycheck audit work/plan.json work/report

The first two commands batch inference and cache results beside the PNG frames. Rerun both when a frame changes. The last command works without ORT. It writes audit.json and an offline index.html with the story and images in a separate directory. Treat that directory as private if the story is private.

The plan contains a story path relative to the plan and an ordered pages array. Split the UTF-8 story with form feeds (U+000C). Each page needs frame (PNG stem), moment (title) and note (reviewer observations). Optional fields are

- counts maps detector labels to inclusive [min,max] visible counts. Use [0,0] for prohibited objects. Check alerts visually because the detector can miss or mislabel objects.
- traits maps recurring names to observed strings. Each nonempty value is compared with the first observation. Use distinct names for different time periods.
- points maps landmark names to [x,y] in 0–1 coordinates from the upper left. Each relations entry is [name,operator,name] with left, above or nearer. Nearer uses relative depth within one frame.
- align_to selects an earlier page by number starting at 1. At least three shared landmarks allow a 2D similarity fit. Residuals include perspective and annotation error. This does not recover a 3D camera.
- bands lists disjoint [left,top,right,bottom] search boxes for thin light strokes on dark timber. Supply points named "screen L" and "screen R". The scan measures stroke count and side. Highlighted edges can cause false positives.

The mask PNG uses one-based detection IDs, zero for background. Proximity is median nonzero depth per visible mask. Reviewers supply expectations, positions and character descriptions. Counts, depth samples and stroke measurements come from the frames.

## Development

    cargo fmt --check
    cargo test --locked
    cargo clippy --all-targets --locked -- -D warnings

src/main.rs handles command arguments, scene assembly and file output. src/rhythm.rs owns segmentation and signal analysis. src/depth.rs recognises depth cues. src/heatmap.rs writes the SVG maps. src/world.rs owns the world schema, rule compilation, prompts and image review. src/report.html renders the embedded report. src/tests.rs checks continuity and error cases.

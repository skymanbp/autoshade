# AutoShade v1.19.0 — the Workshop, and an AI analysis that edits the controls

Everything merged into `main` since v1.18.5 ships here. There is a fourth
mode, the **Workshop**: you say what you want done to a photo in your own
words, and the app plans it and runs its own tools — the develop's controls,
the AI edit, denoise, the stacks, heal, generative fill, export — as ordinary
edits and ordinary version cards. It can work with two photos (lay one on the
other, say where they disagree, put the sky or the ground of one into the
other), run the same steps on every photo of a folder, and keep small tools
you ask it to write. AI Analyze and AI adjust are rebuilt as one mechanism
that edits the develop's controls and measures the result; they no longer run
a reverse fit. The masks, the reverse fit (`match`), the denoiser and the
`.xmp` are v1.18.5's.

The design, the rulings and this document are the maintainer's. The code of
this release was written with an AI coding assistant working under the
maintainer's direction, and every change passed the project's own tests
before it shipped.

## The Workshop

- **A conversation about the photo on the canvas.** The mode page has a
  fourth card. On the left is the **Bench** — the photos this conversation
  can use, called A, B, C…; in the middle the same canvas and version strip
  as every mode; on the right the conversation. Type what you want ("a little
  warmer, and the sky darker", "crop it to 3:2", "clean up the noise", "merge
  it with B as an HDR", "remove what is in the box", "export a small jpg") and
  the analysis model works out which of the app's tools to use and in what
  order. Each step shows as a line while it runs. Every change is an edit you
  can undo or a new card in the strip, and any card opens in the Landscape
  mode to be taken further by hand.
- **What asks first.** Anything that spends paid calls beyond the planning of
  your sentence, takes long, or makes a new card — AI denoise, the stacks, a
  composite, heal, generative fill, Generate image, reverse fit, running or
  deleting a custom module, work over many photos — waits on a plan card that
  lists the steps in plain words and the most paid calls they may make, with
  **Continue** and **Cancel**. Everything else runs at once.
- **A change of the look runs once.** "Darker still" runs it again. **Refine**
  under an answer runs the same words with the AI's own check and up to three
  rounds of rework (at most 8 analysis calls).
- **Stop, and what it spends.** **Stop** stands where Send was while something
  runs; after it no further AI call starts. Under the box, "This conversation:
  N paid calls" counts the AI requests the conversation has sent — calls, not
  money. A conversation is not kept when the app closes; the photo, its edits
  and its cards are.
- **It says what it cannot do.** Painting by hand (brush masks, the clone
  stamp), the lens blur, the Portraits tools, reading or writing an `.xmp` and
  a few more are outside it, and it says so and offers the nearest thing it
  can.

## Two photos

- **Measure.** Put a second photo on the bench and ask how well it lines up.
  The second photo may be another size and from another lens. The Workshop
  lays it on the photo on the canvas and says, for each area you asked about,
  whether it lines up pixel for pixel, in outline only, or not at all, and by
  how many EV the exposures differ; a map in the conversation shows where the
  two disagree and why (another viewpoint, other light, other detail, too
  little detail to compare, not covered). Nothing is changed.
- **Composite.** "Put B's sky into this photo", "use the ground from B, and C
  where B does not reach": that part of B goes into the canvas photo as a new
  card. The border follows the real skyline as the photos' own light shows
  it, and is soft only as wide as the edges in B are soft. B's part is brought
  to the canvas photo's light and colour, its haze is taken off where it can
  be measured, the canvas photo's grain is matched over it, and the canvas
  photo's own small lights are put back. You can ask for the light, the grain
  or the haze to be left alone. Up to three more photos can fill where B does
  not reach, and parts from several photos chain on one plan card.
- **The program states what it measured**, in its own lines and not as the
  AI's opinion: the share seen from another viewpoint, lit differently or not
  covered, how much haze was taken off and how much was left, the grain before
  and after.

## Every photo at once

- "Give the other photos on the bench this look", "brighten every photo of
  the folder and export them": the same steps run on every other photo of the
  bench or of the open folder, one after another, after a plan card that names
  how many photos and the most paid calls. Each photo's earlier develop is
  kept as a version. A photo with unsaved changes in the window is left out
  and counted. One photo that fails does not stop the others, and **Stop**
  works between photos and inside one.

## Modules

- **Built-in modules.** The **Modules** fold under the bench lists the app's
  own modules. The first is the two-photo composite: choose the other photo,
  the area and what to match, then **Measure** or **Run…**, with no planning
  call and no paid call.
- **Custom modules (off until you switch them on).** Ask for a
  tool of your own — "make me a tool that lifts the shadows, with a slider for
  how much" — and the Workshop writes one: a title, up to six sliders and a
  short formula over the photo's pixels. The app checks the formula, tries it
  on a small copy and shows the try; a tool that fails or changes nothing is
  not kept. A kept tool runs on the whole photo, the sky, the ground, the main
  subject or your box, into a new card. A tool reads only the card's pixels,
  uses no network and makes no paid call when it runs. The formula language,
  its limits and the module file are in [Workshop modules](MODULES.md).

## AI Analyze and AI adjust

- **One mechanism: the model edits the controls.** AI Analyze, AI adjust,
  Normal's one-click looks and `autoshade analyze` / `auto` now work the same
  way. The model is shown the develop as it stands, its controls and what the
  sky, the ground and the main subject measure, and answers with edits to the
  controls — sliders, the colour mixer and grading, curves, and masks — and
  with how each area should measure afterwards. A request bound to a place or
  an object ("warm light only on the far mesas") becomes a mask selecting it.
  Your computer renders the edits, measures each area against the stated look
  and scales each edited control until the result gets there, stopping before
  a step clips more of the picture, draws a halo or leaves a seam.
- **Checked against your words.** The result is checked against the whole
  instruction — whether it was carried out, visibly and far enough, and
  separately whether it has a technical defect — and reworked from the best
  develop so far, up to three times. One analysis makes at most 8
  analysis-model calls. The develop is delivered whatever the check says, and
  the check's score and critique are in the rationale.
- **No reverse fit runs in an analysis.** The three-way **Analysis method**
  choice of v1.18 is gone, with `analyze --approach`.
- **AI adjust starts from the card as it is** — hand-edited, reverse-fitted or
  analysed — and keeps every control you did not ask about, your own masks,
  the crop, the lens corrections and a reverse fit's colour field.
- **✕ Cancel in the status bar stops an analysis for real**: no further call
  starts, and a call through the Claude subscription is ended at once.

## The reference library

- **A reference must share this photo's light as well as its scene** —
  daylight, golden hour, dusk, night or overcast. When no finished photo of
  yours does, the develop goes without references and says so, rather than
  following a look made in other light. Your own finished version of the same
  frame always counts.
- `autoshade library-search <photo>` shows the photo's light and each close
  entry's scene and light scores against their floors, with no paid call.

## Settings

- **Two AI roles.** The **analysis model** answers every AI call except image
  generation: AI Analyze and its checks, AI adjust, the AI review, the style
  prompt, the spot detection of heal, and the Workshop's planning. It runs on
  your Claude subscription through the signed-in `claude` CLI (the default)
  or on an OpenAI-compatible API. The **image model** only generates and edits
  images.
- **Models folder.** One field chooses where every local AI model is kept,
  with **Browse…** and the folder in use shown under it. Changing it moves
  nothing: move the old folder's contents yourself, or the models download
  again when each is next needed.

## Canvas

- **Before and After stand at one top and one size side by side**, and a
  single picture is centred in its box.

## Command line

- `autoshade workshop <photo> --say "…"` runs a Workshop conversation without
  a window. Steps that wait for a confirmation in the window run only with
  `--yes`; it prints what was said, each step and how it ended, and the
  requests sent.
- `autoshade pair measure|composite` runs the two-photo blocks on their own
  and prints their reports (`--json` for one JSON document).
- `autoshade module list|check|run` lists the modules, checks a formula or a
  module file without running it, and runs a saved module on a photo.

## Known limits

- **An AI change of the look is not the same twice.** The same words on the
  same photo can come out stronger, weaker or differently placed from one run
  to the next, and a single pass can miss part of a request. In the Workshop a
  change runs once with no check: say it again, or use **Refine**.
- **The two-photo composite hangs on the skyline.** The photo on the canvas
  needs sky reaching its top edge, and the two skylines have to match in at
  least 12 places; otherwise the measure says so and nothing is put in. A
  different viewpoint, different light and things that moved between the two
  shots are stated, not fixed. It was developed and tried on one real pair of
  photographs, a night frame and a dusk frame of one place.
- **A composite keeps the canvas photo's noise.** The part brought in is
  given the grain of the photo it goes into, so on a noisy night frame it is
  as noisy as that frame. Denoise the canvas photo first ("clean up the
  noise") and composite on the denoised card.
- **A composite at full size is slow and needs memory.** A pair of 60 MP RAW
  photos with one fill photo took between nine and ten minutes on the
  development machine. Before it starts it estimates the memory it needs and
  refuses when the computer does not have it.
- **Custom modules are experimental.** The formula language is small on
  purpose: a tool works on the pixels of one card, with no loops and no
  neighbourhood wider than its built-in functions give. A tool's default
  slider values suit the photo it was made on and may need setting on
  another. Run on the sky, the ground or the subject, a tool follows the
  segmentation's soft edge, so a strong change can reach a little past fine
  detail such as bare branches.
- **A whole-photo control and the first mask still redraw everything**, as in
  v1.18.5.
- **An exported `.xmp` declares its starting tone, it does not carry it**, as
  in v1.18.5.

## Known changes

- **AI Analyze and AI adjust need the analysis model.** In v1.18.5 the
  proposal of an analysis and its visual review ran on the image role's key,
  and only its verifier on the analysis role. Every part now runs on the
  analysis role, which defaults to the signed-in `claude` CLI. If you used an
  API key for them, set the analysis model to **API** in Settings → AI models
  and give it a base URL, a key and a model that takes images.
- **The same photo analysed again gives a different develop than v1.18.5
  gave.** Saved develops are not touched.
- **`analyze --approach` is gone**, and the environment variables
  `AUTOSHADE_OPENAI_MODEL`, `AUTOSHADE_IMAGE_EFFORT` and
  `AUTOSHADE_IMAGE_API_FAMILY` are no longer read. A settings file saved by an
  earlier version loads; its old entries for them drop out at the next save.
- **A develop's diagnostics go to the error stream** on the command line, so
  a command that prints JSON prints only that.

## Compatibility

Develops, recipes and `.xmp` files are read and written exactly as v1.18.5
reads and writes them: this release adds no recipe field, so a develop it
saves opens in v1.18.5. The develop store gains a `modules` folder when a
custom module is kept. The settings file gains the models folder, and the
desktop app's preferences the custom-modules switch. Three commands are added
(`workshop`, `pair`, `module`) and one option is removed
(`analyze --approach`).

## Gates

This release adds the Workshop (the library's workshop, pair, custom and
formula modules, the `workshop`, `pair` and `module` commands and the
Workshop's window), rebuilds AI Analyze and AI adjust, and changes the
reference search and Settings. No local three-lane battery was run; the
whole suite, long tests included, ran on the project's online runners on
`23b35de`, the commit that carries this release's code (run 46671714157, 28
jobs, each platform's library tests cut in eight shards). On Linux: library
**2284 passed / 0 failed / 22 ignored**, CLI **36 / 0**, contract 1 + 2 + 2,
doc-tests 0, GUI **436 / 0 / 15**. On macOS: library 2282 / 0 / 22, CLI 36 /
0, GUI 436 / 0 / 15. The debug-assertion library trip: 2284 / 0 / 22. On
Windows, on the maintainer's machine, on the same commit and by name: the
library modules this release changed 1627 / 0 / 14, the five library names
that exist on Windows only among them; the command line 36 / 0; every test
of the desktop window 436 / 0 / 15; the contract programs 1 + 2 + 2. By name
against v1.18.5, the names as the Windows test programs list them: library
2077 → 2310 (+280 / −47, the removed being nine tests that read a Lightroom
export pack and sidecars Lightroom rewrote, which are no longer on the
project's machine, and the tests of the three-way analysis method this
release takes out), CLI 30 → 36 (+7 / −1), GUI 383 → 451 (+70 / −2).
`audit_i18n` 0, the font check (926 of 926 code points embedded) and
`check_doc_drift` (0 findings); clippy 0 warnings on both feature sets, test
code included; the Python suites, all passing: `scripts/` 63 tests and
`python/` (the sidecars, on the processor, with the real weights from the
models folder) 113; `check_docs.py` 28 / 0 / 4 PASS / FAIL / SKIP — the
skipped rows are the test-count claims, which it checks only against a local
battery's transcript. No test makes a paid model call: the Workshop's and
the AI edit's tests answer from stubs on the machine itself.

The rules this release adds were broken by hand, 24 of them and one rule of
the documents' check: what waits on a plan card and the count of paid calls
the card states, Stop, what a run over many photos leaves out and that one
failure does not end it, the composite's three refusals, the limits of a
custom module's formula and the tool that is not kept, the AI edit's three
stops (more clipping, a halo, a seam), the reference search's light floor
and the third revision being the last. The test that guards each turned red,
and each such change was put back byte for byte. Five of them turned nothing
red when first broken — the composite's three refusals, the halo stop and
the last revision; their tests were written for this release, and each then
turned red.

The reverse fit, checked on the reference pair. A build of this release's
code from before its last commits — which change the Workshop's wording, one
window panel's checkboxes and tests, and nothing the reverse fit or the
renderer reads — fitted the pair again at 0.65, 0.85 and 1.0. Against the
same three fits kept from v1.18.5, the recipe, every mask and the render are
the same bytes. The tests that need the calibration photos were run for what
this release touches, the renderer's and the four that read the photos'
saved recipe: 411 / 0 / 4.

The Workshop on real photographs. Before the release the Workshop was run
from the command line on the maintainer's own RAW photographs with the
maintainer's own analysis model: 14 analysis calls, no image call. A change
of the look on five photographs (three singly, two through a run over a
folder) read in the asked direction against the develop each started from; a
save, a measure and a composite of a night frame and a dusk frame of one
place (60 MP each), and three saved custom modules ran and ended as they
said. The full composite of that pair — the denoised night frame, the dusk
frame's ground and one fill photo — made by this release's program is the
same bytes as the master made during development. What was seen and not
changed is under Known limits. The trial ran on a build made before the last
changes, which are to the wording of the command line's report, to what the
window's transcript repeats, and to tests. Not tried on real photographs:
Refine, heal, generative fill, Generate image and the stacks; the window was
not driven by hand.

The commits after `23b35de` (the documents and the version number) change
nothing a long test can read, so the online runs on them set the long tests
aside; the run above is where the long tests ran for this release.

Not run, and why: the other tests gated on the calibration photos (the
reverse fit's and the denoiser's modules are v1.18.5's). The real window was
not opened by the tests; their pictures come from the offline camera. No
Workshop step was run against a paid model in the tests; the stubs stand in
for the planner and the analysis model.

# AutoShade v1.19.1 — the Workshop looks at the other photos on the bench

Everything merged into `main` since v1.19.0 ships here. In the Workshop, a
step can now take another photo on the bench as its reference: "make it look
like B", "in the style of B", "fill the box with the sky from B". On Windows,
the desktop app gives way to other programs while it computes. The develop
engine, the masks, the reverse fit (`match`), the denoiser, the `.xmp`, and
AI Analyze and AI adjust outside the Workshop are v1.19.0's.

The design, the rulings and this document are the maintainer's. The code of
this release was written with an AI coding assistant working under the
maintainer's direction, and every change passed the project's own tests
before it shipped.

## The Workshop

- **A bench photo as the look to reach.** Name up to three bench photos in
  what you ask ("make A look like B", "between B and C") and the adjust step
  shows them to the AI edit as the look to reach, in place of the reference
  library's photos. Each is shown as it is developed now: in the desktop app
  that includes edits you have not saved yet.
- **A bench photo as a reference for the image model.** A generative fill
  and Generate image each take one bench photo you name ("the sky from B",
  "in the style of B"). It goes to the image model as a second picture after
  the photo itself, with a sentence saying what it is.
- **The planner is told what it cannot see.** When the bench holds more
  photos than the request can picture, the planner is told which photos it
  has no picture of. It is also told each photo's frame size, or that the
  size is unknown.
- **A reference that cannot be used is refused with its reason.** A label
  that is not on the bench, the photo on the canvas named as its own
  reference, the same photo named twice, more references than the step
  takes, and a reference inside a step that runs over every photo each stop
  that step with a line saying why. Nothing is spent on a refused step.

The headless `workshop` command takes the same references from the photos
given with `--bench`.

## Windows: the desktop app gives way to other programs

- **Other programs keep answering while AutoShade computes.** Every edit
  develops the photo again on all processor cores. The desktop app now runs
  one priority level below other programs, with its own window kept level
  with them, so another program gets a core the moment it asks for one. On a
  machine doing nothing else a develop takes as long as it did. macOS and
  Linux are unchanged.

## Known changes

- **A custom image endpoint needs a place for the reference.** If you
  describe your image provider with a template in Settings, a fill or
  Generate image that names a bench photo is sent only when the template
  has `{reference}` (or `{reference_data_url}`) among its images, after
  `{image}`; `{reference_note}` is the sentence saying what the picture is,
  and is added after the prompt when the template has no slot for it.
  Without `{reference}` the step is refused before anything is spent, and
  the line says what to add. A request with no reference is sent exactly as
  before. The hint under the template lists the new placeholders.

## Compatibility

Develops saved by v1.19.0 open as they did. No recipe field is added or
removed, and no command or option is added or removed. A custom image
template that uses `{reference}` is not understood by v1.19.0, which refuses
a placeholder it does not know.

## Gates

This release changes the library's AI-edit, image-model and Workshop modules
(advisor, pipeline, generative, the image endpoint's template, workshop) and
the desktop window. No local three-lane battery was run; the whole suite,
long tests included, ran on the project's online runners on `b3c6b67`, the
last commit that changes the program (run 47728552234, 28 jobs, each
platform's library tests cut in eight shards). On Linux: library **2299
passed / 0 failed / 22 ignored**, CLI **36 / 0**, contract 1 + 2 + 2,
doc-tests 0, GUI **439 / 0 / 15**. On macOS: library 2297 / 0 / 22, CLI 36 /
0, GUI 439 / 0 / 15. The debug-assertion library trip: 2299 / 0 / 22. The
commit after it, `fc66048`, adds one test of the window and nothing else; its
run (47744574993, 28 jobs) set the long tests aside, since nothing they read
had changed, and its GUI result is 440 / 0 / 15 on both platforms.

On Windows, on the maintainer's machine and by name: the library modules this
release changed 467 / 0 / 4 on `b3c6b67` — six of them, tests of the
two-photo composite, on a second run, because on the first the machine had
less free memory than the composite asks for and the step refused, as it is
built to; the command line 36 / 0; the contract programs 1 + 2 + 2; every
test of the desktop window 441 / 0 / 15 on `fc66048`, in a clean copy of the
commit. By name against v1.19.0, the names as the Windows test programs list
them: library 2310 → 2325 (+15 / −0), CLI 36 → 36, GUI 451 → 456 (+5 / −0);
one of the five, the test of the window thread's priority, exists on Windows
only. `audit_i18n` 0, the font check (926 of 926 code points embedded) and
`check_doc_drift` (0 findings); clippy 0 warnings on both feature sets, test
code included; the Python suite under `scripts/` 63 tests, all passing
(`python/` is unchanged since v1.19.0 and its suite was not run);
`check_docs.py` 28 / 0 / 2 PASS / FAIL / SKIP — the skipped rows are the
test-count claims, which it checks only against a local battery's transcript.
No test makes a paid model call: the planner, the AI edit and the image model
answer from stubs on the machine itself.

The rules this release adds were broken by hand, twelve of them: a step
naming more references than it takes, the window's unsaved develop of a
reference being the one shown, the refusal under a template with no place for
a reference, the planner being told which photos it has no picture of, the
request saying that its references were named, OpenAI's call saying what its
second picture is, the window thread's priority, the step line naming its
photos, the window's refusal of a fill under such a template, and the
window's own reading of the bench letters (a letter not on the bench, the
canvas photo, the unsaved develop). The test that guards each turned red, and
each such change was put back byte for byte. The last three had no test of
their own in the window; one was written for this release, and each then
turned red.

References on real photographs. Before the release the three steps were run
from the command line on the maintainer's own photographs, with the
maintainer's own analysis model and a custom image endpoint whose template
has the reference's place: an adjust after a bench photo, a Generate image
with a bench photo as its reference, and a fill of a drawn box with one.
Seven analysis calls and three image calls. The adjust moved toward the photo
it was given and named it as its guide; the generated picture followed its
reference; the fill changed the box and nothing outside it. The trial ran on
a build of this release's code from before its last commits, which change
tests, one line of a Settings hint and the window's priority.

Not run, and why: the reference-pair check of the reverse fit and the tests
gated on the calibration photos (the renderer's, the reverse fit's and the
denoiser's modules are byte for byte v1.19.0's). OpenAI's own image endpoint
was not called with a reference; its request is checked against the
documented form by the tests. The real window was not opened by the tests and
was not driven by hand. The priority change is read back from Windows by its
test; whether it ends the slowdown that prompted it is to be seen in daily
use.

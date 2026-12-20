# AutoShade v1.19.2 — saves that keep the last one, masks you can edit part by part

Everything merged into `main` since v1.19.1 ships here: five fixes to the
desktop window and to radial masks. The develop engine outside radial
masks, the reverse fit (`match`), the denoiser, the Workshop, and AI Analyze
and AI adjust are v1.19.1's.

The design, the rulings and this document are the maintainer's. The code of
this release was written with an AI coding assistant working under the
maintainer's direction, and every change passed the project's own tests
before it shipped.

## Saving

- **A second save keeps the first.** Exporting a photo again to the same
  destination folder, after more edits, used to replace the earlier file in
  the workspace. It now lands beside it as `-2`, `-3`, … — the way Normal's
  save already worked — and the status line names the file written. The
  batch export does the same. A file you pick in the save window is still
  replaced, because that window asks first.

## The window

- **Panels re-fit when you let go.** While you drag a side panel's edge, the
  buttons inside keep their width; they fit the new width once, when the
  drag ends.
- **The red mask overlay steps aside while you adjust.** With **Show mask
  overlay** on, moving a slider — the mask's own or any global setting —
  hides the red until about a second after you stop. Moving a mask's knobs,
  painting it or changing its range keeps the red on screen.

## Masks

- **Every part of a mask can be edited.** A mask made of several shapes
  lists them as numbered parts. Click one and **↻ Redraw**, **Edge
  feather**, **Angle** and **Flip** change that part; its 🗑 deletes it, the
  first part included. Deleting the first part is refused, with the reason
  on hover, when the next part could not take its place without changing
  the mask's area.
- **A rotated radial mask turns as a true ellipse.** The rotation used to be
  applied in the frame's stretched width and height, so on a photo that is
  not square a turned ellipse came out skewed and the rotation grip did not
  follow the pointer. It now turns rigidly on the photo, the same way in
  the render, the outline and knobs on the canvas, the grip, and the `.xmp`
  sidecar.

## Compatibility

- **Saved masks keep their look.** A rotated radial mask saved by an
  earlier version is restated once, exactly, on its photo's frame when the
  develop is opened, so it covers the same pixels it did. This needs the
  photo: a develop whose photo can no longer be read is left as it was. A
  radial mask with no rotation is unchanged.
- **Older versions.** v1.18.4 to v1.19.1 open a develop saved by this
  version; a rotated radial mask in it covers a slightly different, skewed
  area there. No recipe field is added or removed, and no command or option
  is added or removed.

## Gates

This release changes the library's radial-mask geometry and the modules that
read a saved develop (render, recipe, pipeline, store, xmp, and the stamp in
advisor and serve) and the desktop window. The whole suite, long tests
included, ran on the project's online runners on `97a6196`, the last commit
that changes the program (run 50592290384, 28 jobs, each platform's library
tests cut in eight shards). On Linux: library **2307 passed / 0 failed / 23
ignored**, CLI **36 / 0**, contract 1 + 2 + 2, doc-tests 0, GUI **447 / 0 /
16**. On macOS: library 2305 / 0 / 23, CLI 36 / 0, GUI 447 / 0 / 16. The
debug-assertion library trip: 2307 / 0 / 23.

On Windows, on the maintainer's machine and by name: the library modules this
release changed 1222 / 0 / 9 and the tests gated on the calibration photos
(the renderer's and the reverse fit's) 418 / 0 / 5, on `d13100a`; the five
library tests that exist on Windows only, 5 / 0; the command line 36 / 0; the
contract programs 1 + 2 + 2; every test of the desktop window 447 / 0 / 16 on
`0dedaa1`, with one red — a Workshop test that took a denoiser installed on
the machine for a missing one; `97a6196` makes its step fail on any machine,
and it then passed. By name against v1.19.1, the names as the Windows test
programs list them: library 2325 → 2334 (+9 / −0), CLI 36 → 36, GUI 456 → 464
(+8 / −0). `audit_i18n` 0, the font check (926 of 927 code points embedded;
the one left is a Greek letter egui carries) and `check_doc_drift` (0
findings); clippy 0 warnings on both feature sets, test code included; the
Python suite under `scripts/` 63 tests, all passing (`python/` is unchanged
since v1.19.1 and its suite was not run); `check_docs.py` 28 / 0 / 2 PASS /
FAIL / SKIP — the skipped rows are the test-count claims, which it checks
only against a local battery's transcript. No test makes a paid model call.

The rules this release adds were broken by hand, thirteen of them: the
numbered export and the numbered batch, the side panel's held width, the
overlay hiding for an effect edit and showing for a coverage edit, the
rigid rotation, the unrotated radial left bit for bit, the exact conversion
of an older radial, its conversion happening once and its stamp, the
controls changing the selected part, and deleting the first part only when
its coverage is kept. The test that guards each turned red, and each such
change was put back byte for byte.

Saved develops. The conversion was run on a copy of the maintainer's own
store: 72 develops, 11 rotated radial masks. The 5 whose photos could be
read were converted on their real frames and cover the same pixels as before
to within 4.2e-7; the 6 whose photo no longer exists were left as they were.

Not run, and why: the reference-pair check of the reverse fit (the fit never
makes a radial mask, and its modules are v1.19.1's). Opening a develop saved
by this version in an older version was reasoned from the older code, not
run. The real window was not opened by the tests and was not driven by hand.

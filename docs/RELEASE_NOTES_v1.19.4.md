# AutoShade v1.19.4 — your own sliders have the last word

Everything merged into `main` since v1.19.3 ships here. A card's develop can
now hold two layers, so that what you adjust by hand always works on top of
what an AI made. How a reverse fit solves a look, the AI denoiser and AI
Analyze are v1.19.3's.

The design, the rulings and this document are the maintainer's. The code of
this release was written with an AI coding assistant working under the
maintainer's direction, and every change passed the project's own tests
before it shipped.

## Manual layer and base layer

- **Your develop goes on top.** What an AI made, a reverse fit's look or a
  generative fill, is now the card's **base layer**. Your own sliders, curves
  and masks are the **manual layer**, applied to the finished picture.
  Saturation at −100 turns a reverse-fitted photo black and white, and the
  manual layer's sliders change a filled-in area along with the rest of the
  photo.
- **It happens by itself.** A reverse fit lands as a base layer with an empty
  manual layer over it (one that finds nothing to match leaves one layer), and
  a fill gives its card the same two layers. The
  adjustments the card already had go into the base layer; the picture does
  not change.
- **The base layer stays adjustable.** On such a card two buttons under the
  **Develop** title, **Manual layer** and **Base layer**, choose which one you
  adjust. The toolbar's **Reset** names the layer it resets.
- **One set of shared settings.** Crop and Transform, lens corrections, colour
  noise reduction, vignette, grain, HDR & SDR and the lens blur belong to the
  card, whichever layer you are on.
- **What it costs.** The manual layer works on the finished picture, so it
  cannot bring back highlight or shadow detail the base layer already clipped.
  Do that on the base layer.

## Cards you already have

They open with the picture and the one layer they were saved with. On a
reverse-fit card, or one that carries a fill, **Edit on top of this look** puts
the current develop into a base layer and starts an empty manual layer over it.
The picture does not change.

## Generative fill

- The image model is shown the base layer's picture, without your manual
  layer and without the lens blur. Sent with the blur, a filled area used to
  come out blurred twice.
- A change on the manual layer no longer calls for a new fill. After a large
  change to the base layer, fill again.

## Lightroom

An exported `.xmp` gives Lightroom the base layer. A manual layer that changes
the picture is named at the export as something Lightroom will not show, so
make the adjustments Lightroom should have on the base layer. Over an `.xmp`
that is already there, a develop that gives Lightroom no slider, curve or mask
sets that file's slider and curve adjustments back to neutral, and the question
before the second click now says so. AutoShade reads both layers back from its own `.xmp`.

## Also changed

- **AI adjust** changes the layer you are adjusting and keeps the other.
- A saved develop this version cannot read, such as one from a newer version,
  is kept under **Versions** before a save in the app or the browser replaces
  or clears it. A save over an empty canvas used to delete it, and the photo's
  other cards with it when those could not be read; that save is now refused.
- In the Workshop, setting Sharpening to 0 on a RAW now turns it off. It used
  to go back to the RAW's starting 40.
- The Workshop always adjusts the manual layer, and says so when the base layer
  keeps a sharpening or noise reduction of its own.
- Picking a colour or brightness range for a mask reads the photo as that mask
  sees it: before the lens blur, and for a mask of the base layer or of a
  one-layer card also before the colour field and the fills.
- On a card whose pixels are an AI image, the **Lens** fold no longer offers
  the camera's lens corrections, and says why. A choice made there was lost
  when the photo was saved and opened again.

## Compatibility

**Do not go back to v1.19.3 or earlier on a photo that has a card with two
layers**, which a fill, any reverse fit that finds a look, and **Edit on top of
this look** give it in this version's window. The older version can show the photo as unedited, hide its
other cards or refuse to save it, and a save there can remove the develop and
the cards it hides. An `.xmp`
exported from such a card reads there as it does in
Lightroom: the base layer's settings, without its colour field or its fills.
Cards with one layer are written exactly as before and draw the same picture,
except that an AI-image card that still held a lens-correction choice opens
without it. No command or
option is added or removed; `match` and `analyze` write a develop with one
layer, and `apply` draws either kind.

## Gates

This release changes the library (a develop's second layer, the renderer
that draws it, and every module that reads, writes, pastes, exports or
adjusts a develop) and the desktop window. The whole suite, long tests
included, ran on the project's online runners on `0a17208`, the last commit
that changes the program (run 51256720129, 28 jobs, each platform's library
tests cut in eight shards). On Linux: library **2380 passed / 0 failed / 23
ignored**, CLI **36 / 0**, contract 1 + 2 + 2, doc-tests 0, GUI **502 / 0 /
16**. On macOS: library 2378 / 0 / 23, CLI 36 / 0, GUI 502 / 0 / 16. The
debug-assertion library trip: 2380 / 0 / 23.

On Windows, on the maintainer's machine, on `0a17208` and by name: the library
modules this release changed **1419 / 0 / 9**, among them the five library
tests that exist on Windows only; the same list again with the calibration
photos read, and the reverse fit's tests gated on them, 1424 / 0 / 9 — six
Workshop tests first failed for want of free memory (each needs about 1.8 GB;
0.6 to 1.4 GB was free) and passed when run again alone on the same build;
the command line 36 / 0, and 36 / 0 with the photos; the contract programs
1 + 2 + 2; every test of the desktop window **503 / 0 / 16**. By name against
v1.19.3, the names as the Windows test programs list them: library 2334 →
2407 (+74 / −1; one test renamed), CLI 36 → 36, GUI 468 → 519 (+51 / −0).
`audit_i18n` 0, the font check (926 of 927 code points embedded; the one left
is a Greek letter egui carries) and `check_doc_drift` (0 findings); clippy 0
warnings on both feature sets, test code included; the Python suite under
`scripts/` 63 tests, all passing (`python/` is unchanged since v1.19.3 and its
suite was not run); `check_docs.py` 28 / 0 / 2 PASS / FAIL / SKIP — the
skipped rows are the test-count claims, which it checks only against a local
battery's transcript. No test makes a paid model call.

Pictures. Sixty one-layer develops (plain, reverse-fitted and filled cards,
each with slider moves) were rendered by a build of v1.19.3 and by a build of
`0a17208` on the same machine: the same file, bit for bit, all sixty. A
two-layer card whose manual layer is untouched gives the same file as its
one-layer card, on a reverse-fitted card and on a filled one, and the two
stored forms of a two-layer card give the same file for each of eight slider
moves: twelve pairs, twelve the same.

The reverse fit. The reference pair was fitted at strengths 0.85, 0.65 and
1.0 by a build of v1.19.3 and by a build of `0a17208` on the same machine:
the recipe, every mask and the render are the same bytes at all three.

The rules this release adds were broken on purpose in a clean copy of
`0a17208`: 23 rounds, 140 edits in all, each round aimed at the tests that
guard its rules, 100 tests between them (46 of the library, 54 of the window).
All 100 passed on the unbroken code; in every round the tests aimed at turned
red, and each round's edits were put back before the next.

Not run, and why: what v1.19.3 or an earlier version makes of a two-layer
card was read from its code, not run. The real window was not opened by the
tests and was not driven by hand.

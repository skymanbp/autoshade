# AutoShade v1.19.3 — reverse-fit toward any card

Everything merged into `main` since v1.19.2 ships here: one change to the
desktop window. The develop engine, the reverse fit's own solve (`match`),
the denoiser, the Workshop, and AI Analyze and AI adjust are v1.19.2's.

The design, the rulings and this document are the maintainer's. The code of
this release was written with an AI coding assistant working under the
maintainer's direction, and every change passed the project's own tests
before it shipped.

## Reverse-fit

- **Any card can be the target.** The Reverse-fit fold's **To** is now a
  menu of every card in the strip — ▣ Original, ◈ Denoised negative,
  ▦ Stacked, ✨ AI generated, ✎ Edited AI image and ◭ Reverse-fit — beside
  the **From** menu it already had. Until now the target could only be the
  ✨ card you stood on or a reference file you picked. **Automatic**, the
  default, is the card you stand on.
- **A card is solved for as it exports.** A ✨ card is read from its image
  file as before. Every other card is first rendered with its develop the
  way it would export (at 2048 pixels on the long edge), and the fit solves
  toward that render. On the card you stand on, the sliders as they are now
  count, saved or not.
- **A picked reference file still comes first.** While one is picked it
  takes the **To** menu's place.
- **The same card at both ends is refused.** When **From** and **To** name
  the same card, the fold says so and offers no fit: solving a card toward
  itself gives nothing new.
- **Extract style** reads the same target, so it works from any card too, and
  from a picked RAW reference.

## Compatibility

No recipe field, command or option is added or removed. A develop saved by
this version opens in v1.19.2 unchanged. The picked **To** card is not saved:
it resets when another photo opens.

## Gates

This release changes the desktop window only. The online run on `ba18874`,
the last commit that changes the program (run 50668666165, 28 jobs), ran
every test whose inputs changed; the 446 long reverse-fit and denoise tests
read nothing this release changed and were set aside (they last ran on
v1.19.2's code, `97a6196`, run 50592290384). On Linux: library **1868
passed / 0 failed / 16 ignored**, CLI **36 / 0**, contract 1 + 2 + 2,
doc-tests 0, GUI **451 / 0 / 16**. On macOS: library 1866 / 0 / 16, CLI
36 / 0, GUI 451 / 0 / 16. The debug-assertion library trip: 1868 / 0 / 16.

On Windows, on the maintainer's machine: every test of the desktop window
**452 / 0 / 16** on `ba18874` — two of them first failed for want of free
memory (each needs about 1.8 GB; 1.79 GB was free) and passed when run again
alone on the same build; clippy 0 warnings on both feature sets, test code
included; `audit_i18n` 0, the font check (926 of 927 code points embedded; the
one left is a Greek letter egui carries), `check_doc_drift` 0 findings; the
Python suite under `scripts/` 63 tests, all passing; `check_docs.py` 28 / 0 /
2 PASS / FAIL / SKIP — the skipped rows are the test-count claims, which it
checks only against a local battery's transcript. By name against v1.19.2, as
the Windows window program lists them: GUI 464 → 468 (+4 / −0; one test
renamed). No test makes a paid model call.

The rules this release adds were broken by hand, eight of them: the any-card
target, the card rendered with its own develop, the live sliders of the
card you stand on, the temporary render removed, the same card refused, the
reference file first, the menu listing every card, and the pick forgotten
when a photo opens. The test that guards each turned red, and each change
was put back byte for byte.

Not run, and why: the library battery on Windows and the reference-pair
check of the reverse fit (no library code changed). The real window was not
opened by the tests and was not driven by hand.

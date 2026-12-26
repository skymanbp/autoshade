# AutoShade v1.19.6 — fill layers that stay, adjusts that stay on the card

Two fixes since v1.19.5. Everything else is v1.19.5's.

## Generative fill

- **A second fill no longer pushes the first one out.** On a large picture —
  a full-resolution fill of a RAW, or any fill on a denoised or stacked
  master — a card could show only one of its fill layers: paint an area and
  fill it, paint another and fill that, and one of the two was missing from
  the picture. Exporting such a card stopped with an error about the raster
  budget. Each fill now takes memory for the area you painted, not for the
  whole frame, so a card draws and exports all of its fill layers.
- **Nothing to redo.** The fill layers you already made are read as they are;
  a card that showed only one of them shows all of them when you open it.
- **The same picture.** A card with one fill layer, or none, renders exactly
  as it did.

## Adjust generated image

- **An adjust changes what you asked for and keeps the rest of the card.**
  Asked to "remove the clouds" from a generated card, the image model often
  took the card's light and colour with them, so the answer looked like an
  edit of the photo the card was generated from. Without a painted area, your
  words went to the model on their own. They now go with the instruction to
  change nothing else — the framing, light, colours and grain stay as the
  card has them — as an AI edit without a painted area already did.
- **Still a model's answer.** The model redraws the whole picture, so small
  differences outside what you named remain possible. Paint the area first
  when only one part may change: nothing outside it is touched.

## Compatibility

No recipe field or command is added or removed. A develop saved by this
version opens in v1.19.5 unchanged, and the other way round.

## Gates

The whole suite, long tests included, ran on the project's online runners on
`05477b9`, the last commit that changes the program (run 51994429242, 28
jobs). On Linux: library **2382 passed / 0 failed / 23 ignored**, CLI
**36 / 0**, contract 1 + 2 + 2, doc-tests 0, GUI **502 / 0 / 16**. On macOS:
library 2380 / 0 / 23, CLI 36 / 0, GUI 502 / 0 / 16. The debug-assertion
library trip: 2382 / 0 / 23.

On Windows, on the maintainer's machine: clippy 0 warnings with and without
the desktop feature, and the develop module's tests with the calibration
photographs read, 427 / 0 / 5. The fill layers of one real card on a 60 MP
master: v1.19.5 renders the card with one of them and refuses it with two;
this version renders it with two and with four, and with one its picture has
no pixel different from the same code before the fix.

Not run, and why: the adjust was not tried against a paid image model; what
is tested is the request it sends. Neither fix was driven by hand in the real
window.

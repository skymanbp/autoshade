# AutoShade v1.19.5 — reverse-fit on the graphics card

Everything merged into `main` since v1.19.4 ships here: the reverse fit can
use the graphics card. The result of a fit, the develop engine, the denoiser,
the Workshop and AI Analyze are v1.19.4's.

The graphics-card work was contributed by
[@Champagnehz](https://github.com/Champagnehz).

## Reverse-fit

- **Render device: CPU or GPU.** The Reverse-fit fold has a new choice. With
  **GPU**, the many small previews a fit tries out are drawn by the graphics
  card. On the maintainer's machine (RTX 4060 Ti, one RAW photo) a whole fit
  took 27 minutes instead of 31; how much you gain depends on your machine and
  the photo.
- **The same result.** The recipe, the masks and the finished picture came out
  the same bytes with the card on and off.
- **RAW photos with lens data work too.** The card also applies the camera's
  lens vignette correction.
- **Off until you choose it.** CPU stays the default, and your choice is
  remembered. Where the card is missing or cannot draw a develop, the
  processor does it.
- **Where it applies.** The choice covers the fit you start in the fold. A
  reverse fit inside the Workshop still uses the processor.

## Compatibility

No recipe field or command is added or removed. A develop saved by this
version opens in v1.19.4 unchanged, and the other way round.

## Gates

The whole suite, long tests included, ran on the project's online runners on
`7a4d869`, the last commit that changes the program (run 51517642758, 28
jobs). On Linux: library **2380 passed / 0 failed / 23 ignored**, CLI
**36 / 0**, contract 1 + 2 + 2, doc-tests 0, GUI **502 / 0 / 16**. On macOS:
library 2378 / 0 / 23, CLI 36 / 0, GUI 502 / 0 / 16. The debug-assertion
library trip: 2380 / 0 / 23.

On Windows, on the maintainer's machine with a real graphics card: the four
tests of the card's previews 4 / 0, one of them a temporary probe that is not
in the repository: 360 random vignette settings, 14.8 million pixels, none
different from the processor's. Clippy 0 warnings with the desktop feature. The
reference pair was fitted by v1.19.4's code, by this code with the card on and
with it off: the recipe, every mask and the render are the same bytes in all
three.

Not run, and why: the tests of the card's previews need a graphics card, so
the online runners do not run them. The speed was measured once on one photo,
with other programs running. The choice was not driven by hand in the real window.

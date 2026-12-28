# AutoShade v1.19.7 — plug-ins in every mode, and a calmer panel

A tool the Workshop writes for you is now a control like any other, and the
panels keep their explanations out of the way until you ask.

## Plug-ins

- **One tool, every mode.** The tools you asked the Workshop for appear in a
  **Plug-ins** section in Landscape, Portraits and Normal. Each has its own
  switch. Switch one on and its sliders appear; switch it off and the photo is
  drawn without it, with the sliders remembered.
- **They belong to the photo.** A plug-in is saved with the photo's
  adjustments, shows in the preview and in every export, and stays with the
  photo even if you delete the tool later. One photo takes up to 8.
- **Reverse-fit and the AI use them.** Both may move the sliders of the
  plug-ins that are on, and never touch one that is off. A reverse fit with a
  plug-in on can solve the photo twice, so it takes longer.
- **Presets**, a **painted area**, a **colour strip with an eyedropper**, and
  a **👁** that shows only what the plug-in works from, where the tool offers
  them.
- **More to build with.** Tools can drag light along a line and away from a
  point, for star streaks and light beams, and can have up to 16 sliders.
  [The module reference](MODULES.md) has the details.

## A calmer window

- **Explanations are on hover.** Each card has one **ⓘ** in its corner; a
  button that cannot be pressed says why when you point at it. Progress,
  errors, and the step of the reverse fit that costs money stay in plain view.
- **Fewer buttons.** Clearing a painted area is a **🗑** beside the brush, and
  it is there only when there is something to clear.
- **Chinese titles are Chinese only**, without the English name behind them.

## Compatibility

**A photo with a plug-in needs this version.** v1.19.6 and earlier refuse to
open its saved develop. A photo that never had one opens in v1.19.6 as before.
Lightroom has no such control, so an exported `.xmp` leaves plug-ins out.

A large photo needs free memory for a heavy plug-in. When there is not enough,
the export stops and says so.

## Gates

The whole suite, long tests included, ran on the project's online runners on
`e324ce5`, the last commit before the version change (run 52211839506, 28
jobs). On Linux: library **2395 passed / 0 failed / 23 ignored**, CLI
**36 / 0**, contract 1 + 2 + 2, doc-tests 0, GUI **509 / 0 / 17**. On macOS:
library 2393 / 0 / 23, CLI 36 / 0, GUI 509 / 0 / 17. The debug-assertion
library trip: 2395 / 0 / 23.

On Windows, on the maintainer's machine: clippy 0 warnings with and without
the desktop feature, the window's tests 510 / 0 / 17, and the develop module's
tests with the calibration photographs read, 427 / 0 / 5. Without a plug-in,
v1.19.6 and this version export a PNG photo to the same bytes; a 56 MP raw
differs in 132 pixels, each by one step of 65,535.

Not run, and why: the AI edit and the AI analysis were not tried with
plug-ins against a paid model; what is tested is the request they send and
how a reply is read.

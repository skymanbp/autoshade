# AutoShade v1.19.8 — three light effects, ready to use

Three plug-ins now come with the app, and plug-ins have better controls. Find
them in the **Plug-ins** section of Landscape, Portraits and Normal; each has
its own switch and is off until you turn it on.

## The three plug-ins

- **Highlight glow**: bright parts give off a soft glow or streaks. You choose
  which brightness and which colours glow, and can tint and scatter the light.
  Six presets come with it.
- **Light beams**: light streams out from a point you choose; dark things in
  its way block it.
- **Star streaks**: small bright lights grow long thin rays.

They and their presets cannot be deleted. Presets you save yourself can.

## Better controls

- **A strip with two edges** picks a range of brightness or of colours, like a
  range mask: drag an edge, or the middle to move it all, and make each edge as
  soft as you like. An eyedropper takes the colours from the photo.
- **Place on the photo**: click or drag on the photo to put a light where you
  want it. The point turns with the photo.
- **↻** appears when a photo holds an older version of a plug-in than the app.
  It takes the new one and keeps the sliders both have.
- **The Workshop can use all of these** in the plug-ins it writes: ask for a
  brightness strip, a colour strip or a light placed on the photo. Asked to
  change a plug-in, it now reads the whole of it first and keeps the rest.
- A plug-in can have up to 24 sliders, and the Workshop can use the three that
  come with the app. [The module reference](MODULES.md) has the details.

## Reverse fit

With a plug-in on, the reverse fit searches its sliders better and comes closer
when the target has such a light. It still switches a plug-in off when the
result is no closer with it. That happens when the light in the target is not in
your photo at all, as a generated picture can invent one: a glow needs a bright
place to start from.

## Compatibility

A photo that uses the new controls needs this version; v1.19.7 refuses to open
its saved develop. A photo without a plug-in opens in v1.19.7 as before. If the
Workshop made you a tool named `highlight-bloom`, `light-beams` or
`star-streaks`, yours is used in place of the app's.


## Gates

The whole suite, long tests included, ran on the project's online runners on
`85f3ca5`, the last commit before the version change (run 52508581804, 28
jobs). On Linux: library **2404 passed / 0 failed / 23 ignored**, CLI
**36 / 0**, contract 1 + 2 + 2, doc-tests 0, GUI **514 / 0 / 17**. On macOS:
library 2402 / 0 / 23, CLI 36 / 0, GUI 514 / 0 / 17. The debug-assertion
library trip: 2404 / 0 / 23.

On Windows, on the maintainer's machine: clippy 0 warnings with and without
the desktop feature, and the tests of the plug-ins and the Workshop, 89 / 0.
The window's tests ran one commit earlier: 501 of 515 passed, and the other 14
timed out while the machine was busy and passed when run again alone.

Not run, and why: no plug-in was written or changed by a paid model with the
new controls; what is tested is the request the Workshop sends and how a reply
is read. The strips and the placed point were tried by the window's tests, not
by hand.

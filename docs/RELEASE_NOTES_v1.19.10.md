# AutoShade v1.19.10 — Reverse-fit can pick plug-ins by itself

## Pick plug-ins automatically

A new checkbox under **Reverse-fit strength**, off by default.

- **Off:** as before. The reverse fit uses only the plug-ins you switched on.
- **On:** when the target is your photo with a light on it (a glow, beams,
  star streaks), the fit finds the plug-in that makes that light, switches it
  on and sets its sliders. Every installed plug-in is tried, the ones you made
  in the Workshop included.
- **Only when the light is there.** The fit takes the plug-in's light off the
  target and looks at what is left. If that is your photo, the plug-in is
  switched on. If it is not (the target is another picture, or one whose
  content was changed), none is, and the fit comes out as it does with the box
  off.
- **Your "off" holds.** A plug-in you switched off on a photo stays off when
  that photo is fitted.
- **On the command line:** `match --plug-ins` and `workshop --plug-ins`.

With the box on a fit takes a little longer, because each plug-in is tried;
when one is switched on, the photo is solved a second time.

[The manual](USER_MANUAL.md#plug-ins) describes plug-ins.

## The layer switch

On a card with two layers, **Manual layer / Base layer** is now one slim switch
in line with the rows around it, in place of two separate buttons.

## Compatibility

Saved photos open as before, in this version and in v1.19.9.

## Gates

The whole suite, long tests included, ran on the project's online runners on
`130d4f6`, the last commit before the version change (run 53215070912, 28
jobs). On Linux: library **2410 passed / 0 failed / 23 ignored**, CLI
**37 / 0**, contract 1 + 2 + 2, doc-tests 0, GUI **520 / 0 / 17**. On macOS:
library 2408 / 0 / 23, CLI 37 / 0, GUI 520 / 0 / 17. The debug-assertion
library trip: 2410 / 0 / 23.

On Windows, on the maintainer's machine: clippy 0 warnings on both feature
sets, the contract programs 1 + 2 + 2, the command line's tests 37 / 0 and the
library tests of the changed modules 93 / 0, both with the calibration photos
read, and the window's tests 521 / 0.

On real photographs: six pairs were fitted with the three plug-ins that come
with the app offered. Two targets carried a glow drawn by the app's own
plug-in, and on both the fit switched that plug-in on and no other. Four
targets were another picture or one with changed content, and on all four the
fit came out the same as with the option off.

Not run, and why: a glow made by other software or by an image model was not
tried, for want of an example, and neither was a fit with local areas with the
option on. The checkbox and the layer switch were tried by the window's tests
and looked at in pictures, not by hand.

# AutoShade v1.19.9 — Fetch models lists the models your provider's call takes

For people who send generative edits to a provider through a request of their
own (**Settings → Image → Image-gen API → Custom**). OpenAI's own call and the
ChatGPT subscription work as before.

## Pick a model that works

- **A template can say where its models are listed.** Add `"models"`, a path on
  the same base URL, and **Fetch models** asks that list; the **Image-gen
  model** picker then offers every model in it. For Venice:
  `"models": "/models?type=inpaint"`.
- **No more OpenAI names under Custom.** The picker used to fall back to
  OpenAI's model names when a provider's list held no image model, and another
  provider's call takes none of them. Now it offers what was fetched and the
  model you have, and when the list names no model for the call a line under
  the picker says what to do.

## The picture's shape

- **`{aspect_ratio}`** is a new placeholder: the shape of the request, as
  `3:2`, `2:3` or `1:1`. Use it where a provider asks for a shape, in place of
  a fixed `auto`, which not every model takes.

[The manual](USER_MANUAL.md) describes the template.

## Compatibility

A template that uses `"models"` or `{aspect_ratio}` needs this version; v1.19.8
refuses it as not valid. Every other template, and every saved photo, works in
both.

## Gates

The whole suite, long tests included, ran on the project's online runners on
`c3c32b0`, the last commit before the version change (run 52809845369, 28
jobs). On Linux: library **2407 passed / 0 failed / 23 ignored**, CLI
**36 / 0**, contract 1 + 2 + 2, doc-tests 0, GUI **518 / 0 / 17**. On macOS:
library 2405 / 0 / 23, CLI 36 / 0, GUI 518 / 0 / 17. The debug-assertion
library trip: 2407 / 0 / 23.

On Windows, on the maintainer's machine: clippy 0 warnings with the desktop
feature, the tests of the template and of the model list, 12 / 0, and the
Settings page's tests, 10 / 0.

Not run, and why: no edit was sent to a provider, because each one is paid
for. Venice's public list of edit models was read by hand: 39 models, 38 of
which say they take `3:2`, `2:3` and `1:1`. The **Fetch models** button was
tried by the window's tests, not by hand.

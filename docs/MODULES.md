# Workshop modules

This page is the reference for the Workshop's modules: what one is, the
file a written module is kept in, the formula language its script is
written in, how it is checked and run, and how a built-in module joins. It
is written so that a photographer, or the AI that the Workshop asks, can
write a module that the app accepts the first time. How to use modules from
the window is in the manual ([Workshop mode](USER_MANUAL.md#workshop-mode)).

## 1. What a module is

A module is a named photo-editing tool that the Workshop can run again and
again. There are two kinds:

- **Written modules** — tools the Workshop writes when you ask for one
  ("make me a tool that lifts the shadows, with a slider for how much"). A
  written module is a small file: a title, a description, up to 24 sliders,
  and a short script in the formula language below. Written modules are off
  until you switch them on in the Workshop.
- **Built-in modules** — tools whose work is a step the app already has, for
  a job too large for the formula language. They need no file and no switch.
  The first is the two-photo composite (section 7).

Three written modules come with the app: `highlight-bloom` (Highlight glow),
`light-beams` (Light beams) and `star-streaks` (Star streaks). They are listed,
run and used like any other, but they and the presets they come with cannot be
deleted. A module saved under one of these names, which the Workshop does only
when asked to replace it, is used in its place; deleting that one brings the
app's back.

The **Modules** fold under the bench in the Workshop and the command line
(`autoshade module`) list and run both kinds. A written module is also a
control of every photo: see [As a control](#as-a-control-of-a-photo) below.

What a run from the Workshop touches: it reads the pixels of the card on the
canvas, and it makes a new master and a new card from them, with the card's
develop carried on top. It reads no other file, writes no other file, uses no
network, and makes no paid call when it runs. The photo itself and the card
it started from stay as they were.

### As a control of a photo

Every written module is listed in the **Plug-ins** section of the Landscape,
Normal and Portraits panels, with a switch of its own and its sliders. There
it makes no new card: it is a setting of the photo, like any slider.

- **Where it is drawn.** After the develop and the straighten, before the
  crop, on the whole picture, in the order the modules were switched on. The
  preview and the export draw it the same way.
- **What is saved.** The photo's develop keeps a copy of the module, its
  slider values and its switch. Deleting or replacing the module later does
  not change a photo that uses it. One photo takes at most 8.
- **Reverse-fit and AI.** Both may move the sliders of the modules that are
  switched on. With **Pick plug-ins automatically** ticked (`--plug-ins`; off by
  default) the reverse fit also switches on any module whose light the target
  has, save one switched off on the photo. They go by the sliders' names, titles
  and ranges, so name a slider after what it does, let its lowest value do
  nothing, and let the effect grow steadily with it.
- **Memory.** An export that would need more memory than is free is refused
  with a message.

## 2. The written module's file

Each written module is one file, `<store>/modules/<name>.json`, where the
store is the app's data folder (on Windows `%LOCALAPPDATA%\autoshade`, or
the folder `AUTOSHADE_DATA_DIR` names). Every file is checked again each
time it is read, whoever wrote it: a file that does not pass is listed as
"cannot be used", with the reason, and never runs. One bad file hides no
other. A file larger than 16 MiB is not read.

The file is JSON with exactly these fields — a field missing, or a field
not on this list, and the file is refused:

| Field | Type | Rule |
|---|---|---|
| `format` | whole number | 1. Another number is refused. |
| `name` | text | 1 to 32 characters, each a lowercase letter, a digit or a dash; the file's own name without `.json`. A built-in module's name cannot be taken. |
| `title` | text | 1 to 64 characters, not only spaces. Shown in the list and on the new card. |
| `description` | text | At most 300 bytes (a Chinese character is 3 bytes). Shown when you hover over the module. |
| `params` | list | At most 24 parameters, each as below. May be empty. |
| `script` | text | The formula (section 3). |
| `made` | whole number | When it was made, in seconds since 1970 (UTC). |

Each parameter is an object with these fields; the last three may be left out:

| Field | Type | Rule |
|---|---|---|
| `name` | text | A lowercase letter, then lowercase letters, digits or underscores; at most 24 characters. Not a name that already means something in formulas: a given name (section 3) or a function's name. Two parameters may not share a name. |
| `title` | text | 1 to 64 characters, not only spaces: the slider's label. |
| `lo` | number | The slider's low end. |
| `hi` | number | The slider's high end; `lo` must be below `hi`, both finite. |
| `default` | number | Between `lo` and `hi`, both included. |
| `choices` | list of text | 2 to 8 names of 1 to 32 characters, for a parameter that is one of a few things. Then `lo` is 0, `hi` is the number of names less one, and the script reads 0, 1, 2, … |
| `role` | text | What the parameter is, so the window can give it a control of its own. `hue`: 0 to 360 degrees, with a colour strip and an eyedropper. `tint`: how strongly that hue is laid on. `across` and `down`: a point of the frame, 0 to 1 from the left and from the top, which the photographer places on the photo; the two come together, with one range, which may reach past both edges alike (−0.5 to 1.5). `peek`: 0 to 1, default 0; at 1 the script shows only what it works from. It is a button, never saved and never exported. One parameter for each of these. `lights` (0 to 100, dark to bright) and `hues` (0 to 360): a band, drawn as one strip with its two edges to drag. A band is four parameters one after the other, all with that role: where it begins, where it is full, where it stops being full, where it ends. A band of hues has an eyedropper, may run past red (its end then below its start), and is every hue at 0, 0, 360, 360. The first one's title names the strip. |
| `only` | object | `{ "param": "kind", "is": 1 }` — shown only while that other parameter, one with `choices`, stands at that choice. |

A parameter is a number in the script, under its name; a slider sets it.

A module's presets are kept beside it, in
`<store>/modules/presets/<name>.json`: a list of up to 64
`{ "title": …, "values": { "<parameter>": number, … } }`. A parameter a
preset does not name stands at its default.

## 3. The formula language

### Statements

A script is a list of lines. Each line is empty, or `name = expression`;
`#` starts a comment to the end of the line. The last line must assign
`out`, and `out` must be an image. A name may be any word of letters,
digits and underscores that does not start with a digit; it may be assigned
again on a later line. A name cannot be used before the line that assigns
it.

There are no loops, no conditions other than the function `where`, no
functions of your own, no text, no reading of single pixels, and nothing
that reads or writes a file or anything else outside the photo.

### Values

Every value has one of three types, known before anything runs:

- a **number**;
- a **plane** — one value for every pixel;
- an **image** — three planes: red, green and blue.

Values are linear light: 0 is black and 1 is the master's white. The app
converts the master to linear light before the script runs and back after.

Operators: `+ - * /`, a leading `-`, and the comparisons `< > <= >=`, which
give 1 where true and 0 where not. Comparisons do not chain (`a < b < c` is
refused; put one in parentheses). Parentheses group as usual. A number
works with a plane or an image; a plane works with an image (the same plane
for each channel); two images work channel by channel. The result has the
larger of the two types.

### Given names

The script is given these names; none can be assigned to:

| Name | Type | What it is |
|---|---|---|
| `src` | image | The card's pixels. |
| `r` | plane | Its red channel. |
| `g` | plane | Its green channel. |
| `b` | plane | Its blue channel. |
| `x` | plane | 0 at the left edge to 1 at the right. |
| `y` | plane | 0 at the top to 1 at the bottom. |
| `area` | plane | 1 inside the area the module runs on and 0 outside, cut exactly as the area comes: the sky and the main subject as the segmentation cuts them, a box with a hard edge, all ones for the whole photo. The app adds no soft edge of its own; `blur(area, …)` softens it. |

Each parameter is also a name: a number.

### Functions

The language has exactly these functions. In the arguments, `v`, `a`, `b`,
`c`, `t`, `lo` and `hi` may be numbers, planes or images unless the line
says otherwise; an element-wise function gives the larger type of its
arguments.

| Function | Arguments | Meaning |
|---|---|---|
| `abs` | v | Absolute value. |
| `sqrt` | v | Square root. |
| `exp` | v | e to the power v. |
| `log` | v | Natural logarithm. |
| `sin` | v | Sine (radians). |
| `cos` | v | Cosine (radians). |
| `enc` | v (linear to the sRGB curve) | Linear light to the sRGB tone curve. |
| `lin` | v (the sRGB curve to linear) | The sRGB tone curve to linear light. |
| `pow` | a, b | a to the power b. |
| `min` | a, b | The smaller of the two. |
| `max` | a, b | The larger of the two. |
| `atan2` | a, b | The angle of the point (b, a), radians. |
| `clamp` | v, lo, hi | v held between lo and hi. |
| `mix` | a, b, t | a + (b − a) × t. |
| `smoothstep` | lo, hi, v | 0 below lo, 1 above hi, a smooth S between. |
| `where` | c, a, b (a where c is not 0, else b) | Chooses per pixel. |
| `luma` | image (Rec. 709) → plane | Brightness of each pixel. |
| `rgb` | a, b, c (numbers or planes) → image | An image from three channels. |
| `red` | image → plane | Its red channel. |
| `green` | image → plane | Its green channel. |
| `blue` | image → plane | Its blue channel. |
| `oklab` | image → image of L, a, b | To the Oklab colour space. |
| `from_oklab` | image of L, a, b → image | Back from Oklab. |
| `blur` | v, radius (thousandths of the long edge, up to 500, numbers and parameters only) | A soft blur of a plane or an image; the radius is the same share of the photo at any size. |
| `streak` | v, degrees, length (thousandths of the long edge, up to 500, numbers and parameters only) | Light dragged both ways along a line, fading with distance: 0 degrees is across, 90 is up and down. |
| `rays` | v, across, down, reach (a point in fractions of the frame, −2 to 3; reach 0.01 to 0.98; numbers and parameters only) | Light dragged away from the point, as beams from a lamp there; a dark thing in the way throws a shadow along the beam. `reach` is the share of the way to the point each pixel gathers from. |
| `curve` | v, x0, y0, x1, y1, … (2 to 16 points, x rising, flat outside them; numbers and parameters only) | A curve through the points, straight between them. |
| `noise` | seed (a whole number written in the script) → plane of unit normal values | The same noise every run for the same seed. |
| `mean` | v → number | The average over the whole frame (all three channels of an image). |
| `percentile` | v, p (0 to 100, numbers and parameters only) → number | The value p % of the frame lies below (all three channels of an image). |

"Numbers and parameters only" means the argument must be known before the
run: written with numbers, parameters, the operators and the element-wise
functions above, never with a plane or an image.

### Limits

| Limit | Value |
|---|---|
| The longest script | 2000 bytes |
| The most statements | 64 |
| The blur radius | above 0, at most 500 thousandths of the long edge |
| The length of a streak | above 0, at most 500 thousandths of the long edge |
| The point of rays | −2 to 3, across and down |
| The reach of rays | 0.01 to 0.98 |
| The points of a curve | 2 to 16 |
| The p of percentile | 0 to 100 |
| The seed of noise | a whole number from 0 to 4294967295, written as a number |
| The parameters of a module | 24 |
| A module's title | 64 characters |
| A module's description | 300 bytes |
| A parameter's name | 24 characters |
| A module's name | 32 characters |

### What the app does with `out`

`out` is clamped to 0..1. Where it is not a finite number the photo's own
pixel is kept, and the count of such pixels is reported. Then it is blended
over the photo by `area`: where `area` is 0 the photo's pixel is kept
exactly, where it is 1 `out` is taken, and between the two they mix.

### Refusals

A refused script is refused before anything runs, with one reason and, when
the reason belongs to a line, that line: `line N: …`, otherwise
`the script: …`. The reasons, by kind:

| Kind | The message says |
|---|---|
| Not the language | a character that is not part of it; a line that is not `name = expression`; a number that cannot be read; a `(` not closed; an expression that ends too early or has something after its end; comparisons that chain |
| Too large | the script is N bytes, more than 2000; it has N statements, more than 64 |
| Names | a name the script does not have; a name used before it is assigned; a given name or a parameter assigned to |
| Functions | a function the language does not have; the wrong number of arguments; an argument of the wrong type (for example, `luma` of a plane) |
| `out` | never assigned; not on the last line; not an image |
| Known before the run | a blur radius, a curve's points or a percentile's p written with a plane or an image; a noise seed that is not a whole number written in the script |
| Out of range | a blur radius, a percentile's p or a curve point outside its range, or a curve whose x does not rise — tried with the defaults when the module is checked, and with your values before a run |

A module's own fields are refused with the field and the rule: the format
number, the name rule, the title or description length, more than 24
parameters, a parameter name that breaks the rule, already means
something in formulas or is used twice, a parameter title, `lo`, `hi` and
`default` out of order, and a file whose `name` is not its own file name.

## 4. Checks, the trial run and memory

Before anything runs, the module is checked: its fields, then its script —
every name, function, argument and type, the limits, and the numbers that
must be known before the run, tried with the defaults. The check also works
out how many planes the script holds at once at most (an image counts 3).

The Workshop can write every field above: ask for a brightness strip, a
colour strip or a point placed on the photo, and it uses the control that
fits. To change a module, say what should be different: it reads the module's
controls and script and writes it again with the rest as it was. (It is given
up to 24 KB of modules at once, the newest first; one left out can be run but
not changed.)

When the Workshop writes a module, it tries it before keeping it: on a
small copy of the photo (1568 pixels on the long edge), over the whole
photo, with the defaults. The try is shown in the chat; the photo does not
change. A module whose try changes no pixel, or fails, is not kept. A
module of the same name is replaced only when you ask for that.

Before a run on the full photo the app works out the memory the run needs:
the planes the script holds at once, plus 7 more (the photo read in, the
result and the area), at 4 bytes a pixel each, plus the allowance for
reading the master. When the computer's free memory is below that, the run
is refused before any pixel is read, and the message gives the plane count,
the estimate and the memory free.

## 5. Running a module

A run takes the module, values for some or all of its parameters (the rest
take their defaults; a value outside its slider's range is refused), and an
area: the whole photo, the sky, the ground, the main subject, or the box you
drew on the canvas (refused when no box is drawn). The result is a new
master and a new card named after the module ("Shadow lift 1"), with the
card's develop on top; the canvas moves to it.

- **From the window** — open the module's row in the Modules fold, set its
  sliders and its area, and press **Run…**. It waits on a plan card;
  **Continue** runs it.
- **From a sentence** — "use my shadow lift on the ground". The Workshop
  puts the same step on the same plan card. While written modules are
  switched off, the Workshop is told nothing of them and refuses their
  steps with a line that says where the switch is.
- **Over many photos** — inside "every photo" work (the Workshop's `each`)
  a module may run on each photo, on any area but the box.
- **From the command line** — no model call in any of these, and no
  switch: the command line reads and runs the saved modules directly (a
  Workshop conversation on the command line offers them with `--modules`):
  - `autoshade module list` lists the built-in modules first, then the
    written ones with their parameters and the day each was made; a file
    that cannot be used is listed with why.
  - `autoshade module check <file>` checks a module file (JSON), or a bare
    script (any other text, checked with no parameters), and prints each
    name's type and the planes held at once, or the refusal.
  - `autoshade module run <name> <photo> [--set name=value …] [--area …]
    [--box L,T,R,B] [--a-master FILE] [--json]` runs a saved module on a
    photo at full size into a new 16-bit TIFF in the Delivery folder, and
    prints what it changed.

## 6. A complete example

A module that brightens the darkest parts of a photo, with a slider for
how much and one for how soft the edge of the lifted part is. Saved as
`<store>/modules/shadow-lift.json`:

```json
{
  "format": 1,
  "name": "shadow-lift",
  "title": "Shadow lift",
  "description": "Brightens the darkest parts of the photo and leaves the rest alone.",
  "params": [
    { "name": "lift", "title": "How much", "lo": 0, "hi": 1, "default": 0.4 },
    { "name": "softness", "title": "Soft edge", "lo": 1, "hi": 100, "default": 20 }
  ],
  "script": "# how dark each pixel is, 1 in the deepest shadows\nl = luma(src)\ndark = 1 - smoothstep(0, 0.25, l)\n# soften the edge between lifted and untouched\nmask = blur(dark, softness)\nout = src * (1 + lift * mask)",
  "made": 1764460800
}
```

Line by line: `l` is each pixel's brightness; `dark` is 1 in the deepest
shadows and falls to 0 at a linear brightness of 0.25; `mask` softens it
over `softness` thousandths of the long edge; `out` brightens each pixel by
up to `lift` times itself where the mask is 1. `autoshade module check
shadow-lift.json` prints each name's type and how many planes it holds at
once.

## 7. Built-in modules

A built-in module is a module whose work is a step the app already has —
for a job too large for the formula language. It is listed in the Modules
fold and by `autoshade module list` before the written modules, marked as
built in. It has no script and no file, cannot be replaced or deleted, and
no written module may take its name. It is not behind the switch for
written modules: that switch is about running scripts the AI wrote, and a
built-in runs the app's own code only.

What a built-in is made of, in the app's code:

- a name (a valid module name), a title and a description (translated);
- its inputs, each one of: another photo on the bench; more photos on the
  bench (in the order you tick them); an area; a switch with its default,
  read from the app's own default for that step;
- its buttons, each building exactly the step the Workshop's planner would
  give for the same choices.

A button hands its step to the Workshop as a plan of one step: a step that
asks first waits on the same plan card, and the result is the same as when
you ask in words — the same lines, the same card, the same undo. No
planning call and no paid call is made, and the conversation keeps a line
of what was run, so a later message can refer to it. While a built-in
cannot run (no photo open, too few photos on the bench, something already
running) its row says what it needs. Asking the Workshop to run a built-in
as a written module is refused with the step to use instead; on the command
line, `autoshade module run` with a built-in's name names its own command.

### How a built-in is added

Built-in modules are added by the app's makers. A feature joins as one only
when it is too large for the formula language and the project's owner has
agreed.

### The two-photo composite

The first built-in module (`composite`). It brings part of another photo on
the bench into the photo on the canvas, with its light, grain and haze
matched, as a new card. Its inputs: the other photo; the area of it to bring
in (the whole photo, the sky, the ground, the main subject or your box);
three switches — match the light, match the grain, take off the haze — all
on at the start, as the composite's own defaults; and more photos taken at
the same moment that reach where the other photo does not. **Measure**
shows how well the two line up, with a map of where they disagree, and
changes nothing. **Run…** puts the composite on a plan card; **Continue**
makes the new card "Composite 1". On the command line it is
`autoshade pair composite`.

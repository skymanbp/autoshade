# AutoShade user manual

The operating manual for AutoShade — the desktop app, the CLI, and the
embedded web UI; it describes the current release named in the README.
Downloading a release and the first run are in the README's
[Install and quickstart](../README.md#install-and-quickstart), and
[Install, upgrade, and uninstall on Windows](#install-upgrade-and-uninstall-on-windows)
below is what the installer does the second time it is run; what the program
is, what is new in it, and how it works are the README's opening sections;
subsystem boundaries are in [ARCHITECTURE.md](ARCHITECTURE.md) and the
algorithms in [TECH_STACK.md](TECH_STACK.md).

- [Choosing a mode](#choosing-a-mode)
- [Normal mode](#normal-mode)
- [Portraits mode](#portraits-mode)
- [Workshop mode](#workshop-mode)
- [1. Open and inspect a photo](#1-open-and-inspect-a-photo)
- [2. Develop the image](#2-develop-the-image)
- [3. Add local masks](#3-add-local-masks)
- [4. Use versions and variants](#4-use-versions-and-variants)
- [5. Export](#5-export)
- [CLI reference](#cli-reference)
- [Lightroom and XMP interoperability](#lightroom-and-xmp-interoperability)
- [Configure and use the AI features](#configure-and-use-the-ai-features)
- [Privacy, trust, and paid-feature boundary](#privacy-trust-and-paid-feature-boundary)
- [Check for updates](#check-for-updates)
- [Install, upgrade, and uninstall on Windows](#install-upgrade-and-uninstall-on-windows)

## Choosing a mode

The desktop app opens on a mode page every time it starts: four cards, and a
click on one enters the workspace. The card you chose last is marked
**Last used**. Inside the workspace the mode's name is the first button of the
toolbar; it brings the page back, and the open photo, its edits and the
library stay as they are. The switch at the top right of the page,
**English** · **中文**, changes the app's language at once; both names are
always shown in their own script.

| Mode | What the workspace shows |
|---|---|
| **Landscape** | Everything — the workspace as it was before modes existed. |
| **Portraits** | Everything, with a **Portraits** panel of its own at the top of the side panel — the people, the skin, the eyes and the background; see [Portraits mode](#portraits-mode). |
| **Normal** | A short panel of its own for phone and jpg photos — one-click looks, four sliders, a noise switch and saving as jpg; see [Normal mode](#normal-mode). The Open dialog lists jpg and other rendered images before RAWs. |
| **Workshop** | The canvas between a bench of photos and a conversation: you say what you want and the AI does it with the app's own tools; see [Workshop mode](#workshop-mode). |

A mode changes only which controls are drawn. Recipes do not record it, every
photo opens in every mode, and the CLI and the web UI do not have modes.

## Normal mode

Normal is for photos from a phone or any jpg. Its panel answers four questions,
top to bottom, and shows nothing else.

**One-click look.** Six cards — **Natural**, **Bright & clean**, **Warm**,
**Cool night**, **Film** and **Black & white**. A click sends the photo to the
AI with a short description of that look, and the result lands on the photo;
`Ctrl+Z` goes back. Only **Black & white** turns the photo grey. Or click
**Match my reference photos…** and pick a folder of photos whose look you
like: the app reads the folder on this computer (the first time it downloads
a 1.5 GB model to do so), then the AI looks at your photo together with up
to three photos from the folder that are most like it in scene and light,
and gives yours their look. Each of those reference photos is billed as one more picture. While
the folder is read, saving, the noise switch and the other buttons that start
work wait for it, and the look is made for the photo you picked the folder
on; if it cannot start, the line says so. The
folder is kept in Normal's own reference file, so it never replaces the
reference library you built in Landscape. **Look strength** sets how strong
the look is (65 by default). The line under it says what happened; without
the analysis model set up in Settings (⚙) the app uses a simple built-in look
instead and says so.

**Fine-tune.** **Brightness**, **Contrast**, **Warmth** and **Vividness** take
the photo further from where the one-click look left it. Warmth runs from −100 (cooler) to
+100 (warmer); 0 is the camera's own colour, and the two ends halve or double
the colour temperature. **Back to the one-click result** puts the four sliders
back where the last one-click left them.

**Noise.** **AI denoise** cleans grain out of the photo. It is the same AI
denoise as **AI Denoise now** in Landscape, at the same strength. It helps
most with night and dark phone photos. It takes a moment; then the preview
shows the cleaned photo, and that is what **Save as jpg** saves. Turn the
switch off to see the photo without it again, and on again to bring the
cleaned one back without waiting a second time; your slider changes stay
either way. The first time, the noise model is downloaded (about 72 MB).

**Save.** **Save as jpg** saves the photo with its look as a jpg at the
quality you pick (High, Medium or Small file); the original file is never
changed. It never goes next to the photo: hover over the button to see
where it goes — the app's output folder (change it in Settings), the folder
you last saved to, or a question each time, the same destination the full
workspace's Export uses. `Ctrl+S` and `Ctrl+E` do the same as the button.
The status bar says **unsaved changes** once the look differs from how the
photo opened or was last saved, and **saved as jpg** right after a save (the
folder-wide save counts for the open photo too; turning **AI denoise** on or
off changes the picture, so the bar says **unsaved changes** until that one is
saved). A save never replaces a photo saved earlier under a name the app
made: when the folder already holds a jpg of that name, the new one gets a
number — `name-2.jpg`, then `name-3.jpg` — and the line says which file was
written. A name you pick yourself in the save window is yours to replace. The app never saves into the folder the photo itself
is in; if you pick that folder, it says so and you pick another.
**Apply this look to every photo in the folder** first settles that folder
(if you cancel, nothing changes), then gives every photo of the folder open
in the library the same look and saves each one there as a jpg.

The toolbar keeps only the mode button, **Open photo…**, undo and redo,
**Compare** (click again for the photo alone; hold `B` to see the original)
and Settings. The library shows the folder and its thumbnails; the canvas
keeps **Fit** and **1:1**; there is no strip of versions under it — each
one-click replaces the look, and undo brings the previous one back. Switch to
Landscape from the mode button for every other control; the photo and its
look come along.

## Portraits mode

Portraits keeps the whole workspace and adds one panel at the top of the side
panel, in four groups, top to bottom.

**People and background.** **🤖 Find people and faces** finds the person and
every face in the photo, on this computer: the person the same way
**🤖 Select subject** does, the faces and eyes with Google's MediaPipe face
finder. MediaPipe is a Python package of its own — install it once with
`pip install mediapipe` into the Python the app uses (Settings → Advanced,
**Python interpreter**); the first run downloads its small face model (about 3.8 MB).
MediaPipe pulls in `opencv-contrib-python`, which shares one `cv2` folder with
`opencv-python`: uninstalling either one means reinstalling the other, and
installing everything from `python/requirements-common.txt` in one go keeps the
two at the same version. The
line under the button says how many faces were found. The search adds four
masks to the photo — **Face**, **Eyes**, **Skin** (the face, narrowed to the
colour of its skin) and **Background** (everything but the person) — which
also appear in the mask list, where every other mask control works on them.
On a card with [two layers](#manual-layer-and-base-layer) they join the layer
you are adjusting; when they are in the other one, the groups below say so.
Searching again moves the masks of the layer you are adjusting onto the new
result and keeps their sliders; a search that finds no face takes the
**Face**, **Eyes** and **Skin** masks away, on both layers.
**✨ AI portrait look** sends the photo to the AI with a short description of a
portrait look — softer skin, brighter eyes, a calmer background — at the
**Look strength** you set; it needs the analysis model in Settings (⚙), and
`Ctrl+Z` goes back. The faces, eyes and background the AI asks for are found
on this computer the same way, never from coordinates the AI makes up. The
look replaces the photo's look; the masks the search made come back under it,
with their sliders at zero, and so does the background blur.

**Skin.** **Soften skin** smooths the skin's fine texture, **Skin warmth**
makes it cooler or warmer, and **Skin colour intensity** paler or richer —
each on the skin only. **Keep skin natural** is on by default. While it is on,
skin colour can be made only a little richer (up to +15), warmer or cooler
(up to 10.67 either way — the same warmth that 20 was up to v1.18.3, before
the slider came to reach about twice as far; with the switch off it runs to
100) or shifted in tone (up to 8°); softening stops before
skin looks fake (fine texture no lower than −60, local contrast no lower than
−40); and skin is never sharpened. The limits hold for your own changes —
here and in the mask list — and for the AI's alike, on the face and skin
masks. Turn it off to go further. If a photo's saved edits already go
further, the switch opens off for that photo, and nothing is changed until you
turn it on — the same when you switch to Portraits with skin values set past
the limits in another mode, or undo back to such an edit; turning it on brings those values back within the limits, and the
status line says how many. **🤖 Remove blemishes** has the AI find small
spots and blemishes and heals each from the skin around it, the way
**🤖 AI heal (auto)** under **Heal (pixel)** does, but only the spots on the face (the heal of a spot at the face's edge
reaches a little past it); it needs the faces found and the analysis model in Settings (⚙),
the status line says how many spots were healed on the face, and `Ctrl+Z`
goes back. When no face was found, this group and the
next are greyed and say **No face found in this photo**.

**Eyes.** **Brighten eyes** lifts the eyes by up to 1.5 stops; **Crisp eyes**
brings out the detail in them.

**Background.** **🤖 Prepare the background blur** measures how far away every
part of the photo is, on this computer, the way the Develop panel's Lens Blur
does (the first run downloads a 1.3 GB model). When it is done the focus is
set on the face and **Keep the person sharp** is switched on — once a face and
the person were found — so the whole person stays sharp however far the blur
reaches. **Blur amount** and **Sharp range** set
how strong the blur is and how deep the sharp part is. **Darken background**
and **Fade background colour** work on everything but the person; they need
only the person to have been found, not a face. Like the Lens Blur, the blur
is drawn here and in every export from this app, and a Lightroom sidecar
cannot carry it.

## Workshop mode

The Workshop is a conversation about the photo on the canvas, and about the
other photos you put beside it. You type what you would like done, in your own
words; the AI works out which of the app's own tools to use and in what order,
and the app runs them on the photo on the canvas. Nothing
in it is a black box: every change is an ordinary edit you can undo, or an
ordinary version card in the strip, and any card can be opened in the
Landscape mode and taken further with the sliders.

**The screen.** On the left, the **Bench**: the photos this conversation can
use, called A, B, C… — the open photo stands on it, **+ Add photo…** adds
another, a click puts one on the canvas, ✕ takes one off. In the middle, the
same canvas and version strip as every mode; drag a box on the canvas to point
at an area ("make this part brighter", "remove what is in the box"). On the
right, the **Conversation**: your lines, the workshop's answers, one line per
step as it runs (◌ running, ✓ done, ✕ did not work), and the box you type in —
Enter sends, Shift+Enter starts a new line, and while an input method is
composing, its Enter stays with it. The text of the conversation can be
selected and copied. The toolbar keeps open, undo, redo, compare, save, export
and settings.

**What you can ask.**

| You say, for example | The workshop uses |
|---|---|
| "a little warmer, and the sky darker" — light, tone, colour, the sky, the subject; "make it look like B" | the AI edit of AI adjust (from the develop as it stands) or AI Analyze (from the photo as it opened), one pass; up to three bench photos you name, each as it is developed now, are the look it reaches |
| "more sharpening", "less grain", "turn off the vignette" | the develop's own controls: detail, noise, lens corrections, effects |
| "crop it to 3:2", "straighten it", "turn it right" | crop, aspect, straighten, quarter turns |
| "clean up the noise" | AI denoise, into a new ◈ card |
| "merge it with B as an HDR" | the four stacks — HDR, exposure fusion, focus and noise — with the bench photos you name, into a new ▦ card |
| "how well does B line up with this one?", "does B's sky fit?" | measure: B laid on the canvas photo, and a map of where the two disagree (see [Two photos](#two-photos-in-the-workshop) below) |
| "put B's sky into this photo", "use the ground from B, and C where B does not reach" | composite: that part of B put into the canvas photo with the light, grain and haze matched, into a new ▦ card |
| "heal the spots", "heal what is in the box" | the heal, found by the AI or in your box, on the card's own pixels |
| "remove what is in the box", "take the wires out on the left", "a clear blue sky", "the sky from B" | generative fill: the box you drew, the sky or the main subject (cut out by the segmentation sidecar), or the area the image model finds from your words; a fill layer on the card; one bench photo you name goes to the image model as a reference |
| "make it look like a film still", "in the style of B" | Generate image, into a new ✨ card; one bench photo you name goes to the image model as a reference |
| "turn that look into sliders" | reverse-fit of the latest generated card, into a new ◭ card (the look is its [base layer](#manual-layer-and-base-layer)) |
| "export a small jpg", "save" | Export (to the Destination in Settings — set to ask each time, the save window opens; closing it ends the message there) and Save develop |
| "undo that", "go back to the original card", "start over" | undo / redo, switching cards, and the photo as it opened (on a card with two layers, both are cleared) |
| "give the other photos on the bench this look", "brighten every photo of the folder and export them" | each: the same steps on every other photo of the bench or of the folder, one after another (see **Every photo at once** below) |
| "make me a tool that lifts the shadows with a slider", "use my glow on the sky", "delete the glow tool" | custom modules, once switched on: a tool of your own, made, run and deleted (see **Custom modules** below) |

It can also simply answer, ask you a question back, or say plainly that
something is not one of the things it can do, and offer the nearest thing it
can.

**What asks first.** Anything that spends paid calls beyond the one sentence,
takes long, or makes a new card waits for you: AI denoise, the stacks, a
composite, heal, generative fill, Generate image, reverse-fit, running or
deleting a custom module, and work over many photos. The workshop
shows them on one plan card — the steps in plain words and the most paid calls
they may make — with **Continue** and **Cancel**; nothing of it runs before you
answer, and Cancel runs none of it. Everything else runs at once, and undo
covers it. A new message while a plan waits drops the plan, with one exception:
when the plan's steps make no paid call themselves (AI denoise, a stack, a
composite, a heal of your box, a reverse-fit, a custom module's run or
deletion, or work over many photos whose steps make none) and
the AI's answer to your message repeats exactly those steps — you typed
"continue", say — they run as if you had clicked **Continue**. A plan that can
spend paid calls still needs the button.

Before a stack's plan card shows, the workshop checks that the photos can be
stacked at all — the same size and the same lens frame — and says why not when
they cannot, so you are not asked to confirm a stack that would fail.

**Refine.** A change of the look runs once, with no AI check, because in a
conversation you are the judge — say "darker still" and it goes again. When
you want the AI to check the result against your words and rework it,
**Refine** under the answer runs the same words again with the AI's check and
up to three rounds of rework: at most 8 analysis calls, which the line shows
while it runs.

**When a step does not work.** The workshop tells the AI what went wrong and
lets it try another way or tell you; one message makes at most three planning
calls, and past that it says it stopped there.

**Stop.** While something runs, **Stop** stands where Send was. After Stop no
further AI call starts; a call through the Claude subscription is ended at
once, and a request already sent to an API endpoint is left to finish on its
own and its answer is thrown away. The status bar's **✕ Cancel** in the other
modes stops an AI analysis the same way.

**What it spends.** Under the box, "This conversation: N paid calls" counts the
AI requests this conversation has actually sent — the workshop's own planning
and every AI step — calls, not money. **New conversation** starts the talk and
the count over; the photo, its edits and its cards stay as they are. A
conversation is not kept when the app closes.

**Every photo at once.** "Give the other photos this look", "brighten every
photo of the folder and export them": the workshop runs the same steps on
every OTHER photo of the bench, or of the folder the library strip shows —
never on the photo on the canvas; to change that one too, say so and it does
the steps there first. The steps it can run on each photo are: this photo's
look (copied as Paste copies it, the crop left out), a change of the look in
words (one pass, no Refine), the develop's own controls, the aspect and the
turn, AI denoise, a custom module once they are switched on (on any area but
the box), Export and Save; each photo's develop is saved when its
steps are done, and its earlier develop is kept as a version, as a paste
keeps it. It always waits on a plan card, which names how many photos and the
most paid calls they may make together. A photo with changes the window holds
unsaved is left out and counted, so they are never written over. The exports
go to the Destination in Settings; set to ask each time, the workshop asks for
a folder once, before it starts. The top bar shows how far it has got, and
**Stop** stops it between photos and inside one; the photos already done keep
their new develop. It ends with one line: how many were done, left out, and
failed, with the first failure's reason. When the base layer of some of them
keeps a sharpening or noise reduction the steps set, a second line says on how
many. One photo that does not work does not stop the others.

**Built-in modules.** The **Modules** fold under the
bench always lists the app's own built-in modules first, marked as built in,
whether the switch below is on or off. The first is the **Two-photo
composite**: open its row, choose the other photo on the bench, the area of
it to bring in (the whole photo, the sky, the ground, the main subject or your
box), whether to match the light, match the grain and take off the haze (all
three start on, as the composite's own defaults), and any more bench photos
that reach where the other photo does not. **Measure** lays the other photo on
this one and shows its lines and the map in the chat, as a measure you asked
for in words does; nothing changes. **Run…** puts the composite on a plan card,
and **Continue** makes the new ▦ "Composite" card, exactly as when you ask in
words. Neither makes a planning call or any paid call, and the chat keeps a
line of what was run, so a later message can refer to it. While it cannot run
— one photo on the bench, no photo open, or something already running — its
row says what it needs. A built-in module cannot be deleted or replaced, and a
tool the workshop writes cannot take its name.

**Custom modules.** Off until you switch it on — **Let the
Workshop write and run its own tools (experimental)** in the **Modules** fold
under the bench. Then you can ask the
workshop for a photo-editing tool of your own — "make me a tool that lifts
the shadows, with a slider for how much" — and it writes one: a title, a
description, up to 24 sliders, and a short formula over the photo's pixels.
The app checks the formula, tries it on a small copy of the photo and shows
the try in the chat; the photo itself does not change, and a tool whose try
changes nothing, or fails, is not kept. A kept tool is listed in the fold;
hover over it for its description. Run it by asking ("use my shadow lifter on
the ground") or from the fold: open its row, set its sliders and its area —
the whole photo, the sky, the ground, the main subject, or your box — and
**Run…**. Either way it waits on a plan card, and **Continue** puts the result
in a new ▦ card named after the tool ("Shadow lifter 1"). Every tool is also
a control in the other modes ([Plug-ins](#plug-ins)). A tool reads only
the card's pixels and writes only its new card; it uses no network, and
makes no paid call when it runs — making one costs the one planning call of
your message. **✕** deletes a tool (it cannot be brought back; the cards it
made stay); the three plug-ins that come with the app have none. Switched off, the workshop is told nothing of them and refuses
their steps with a line that says where the switch is. The module file, the
formula language with every function and limit, the checks, the memory a
run needs and how a built-in module joins are in
[Workshop modules](MODULES.md).

**What it cannot do yet.** Borrowing only the detail of one photo into
another; a reference photo inside an each; anything painted by hand — brush
masks, picked colours, the clone stamp; the lens blur and the Portraits panel's face, skin and eye tools;
renaming or deleting cards and versions; Normal's one-click looks; building the reference library; reading or
writing a Lightroom `.xmp`; and the generated image's own AI adjust. The
CLI's `workshop` command runs the same conversation without a window ([CLI reference](#cli-reference)).

### Two photos in the Workshop

Put a second photo on the bench (**+ Add photo…**) and talk about the two:
"how well does B line up?", "put B's sky into this photo". The second photo
may be another size and taken with another lens; it does not need to be a
frame of a stack. Each bench photo keeps its letter for the whole
conversation — a photo you take off keeps its letter too, so no other photo
is ever called by it. A **New conversation** gives the letters afresh.

**Measure.** Runs at once and changes nothing. The workshop reads both photos
at 2048 px on the long edge, lays B on the photo on the canvas and says, for
each area you asked about, whether it lines up pixel for pixel, in outline
only, or not at all, and by how many EV the two exposures differ. It also
draws a map of where the two disagree, shown as a picture in the
conversation; a click opens it large over the canvas. On the map, the photo
in grey is where the two agree; red is the same detail seen from a slightly
different place (it lines up only after a shift); yellow is lit differently;
blue is different detail (something moved, or is not there in the other
photo); flat light grey is too little detail above the noise to compare; and
purple is the part the other photo does not reach. The AI then reads the
numbers and the map and answers you, or goes on to the next step.

**Composite.** Puts one part of B — the whole frame, the sky, the ground, the
main subject, or the box you drew — into the photo on the canvas, as a new
master. It waits on a plan card like the stacks. The sky, the ground and the
subject are cut by the local segmentation sidecar, and the border between the
two photos is read from the photos' own light: it follows the real skyline,
and it is soft only as wide as the edges in B are soft. Then B's part is
brought to the canvas photo's light and colour over large areas, B's haze is
taken off where it can be measured, the canvas photo's grain is matched over
it, and the canvas photo's own small lights (a lamp, a lit window) on that
part are put back over it. You can ask for the light, the grain or the haze to
be left alone. The composite starts from the card on the canvas — a denoised
card, for example — and lands as a new ▦ card, **Composite 1**,
**Composite 2**, …, carrying the canvas card's develop; the canvas switches
to it. Undo on a composite card with nothing left to undo goes back to the
card it came from; the composite card stays in the strip.

**Fill photos.** When B does not reach the whole frame, name up to three more
bench photos taken at B's moment ("and C where B does not reach"). Each is
laid on the canvas photo on its own, matched to B where the two overlap, and
used only where B has nothing; the workshop says how much of the frame each
one filled and how far apart the two sat where they overlap. A fill photo
that cannot be laid on the canvas photo is left out, and the workshop says
why.

**Three photos and more.** Several measures asked for together run together
("how do B and C line up?"): each says its numbers and draws its map, and the
AI answers once, with every map of the message in front of it. Parts from
several photos are a chain of composites on one plan card ("the sky from B,
the ground from C"): they run in order, each on the new card the one before
made, so the second composite card holds both. The AI is shown at most 8
pictures each time it is asked: the canvas, the photo as it opened, the maps,
then the other bench photos — each on its own while they fit, and past that
the ones you or the plan named on their own and the rest as contact sheets of
up to 12 small pictures, each tile marked with its letter.

**What it says rather than hides.** After a measure or a composite the
program itself adds plain lines, not the AI's guesses:

- an area that lines up only in outline: its detail cannot be borrowed, it
  can only be put in whole;
- the share of an area seen from another viewpoint in the other photo, and
  how far the same detail sits away there — no step can undo that;
- the share lit differently, which matching the light cannot fully fix;
- the share showing different detail, or too little detail to compare;
- the share of an area the other photo does not reach, which keeps the canvas
  photo's pixels;
- the share of the skyline where there was nothing to measure the fit on, so
  the position there is estimated, not measured;
- how much haze was taken off, and how much was left because taking more
  would bring out noise;
- the grain before and after, and how many of the canvas photo's own lights
  were kept out of the light match.

**What it cannot do.**

- The fit hangs on the skyline: the photo on the canvas needs sky reaching
  its top edge, and the two skylines have to match in at least 12 places.
  Otherwise the measure says so and nothing is put in.
- Where the skyline has nothing to measure on — a flat, featureless stretch
  of horizon — the position is carried over from the measured parts and is
  less certain there; the line above says how much of the skyline that is.
- A different viewpoint and different light or shadows are stated, not
  fixed; something that moved between the two shots shows as different
  detail.
- A composite needs the photo on the canvas unturned, as a stack does: turn
  it back to 0 first.
- One photo cannot be measured twice in one go; ask again after the answer.
- It is large work at full size. Before it starts, the composite estimates
  the memory it needs and refuses, with the two numbers, when the computer's
  free memory does not hold it. On this development machine, a pair of
  9504 × 6336 (60 MP) RAW photos with one fill photo, putting in the ground,
  took 9 min 21 s to 9 min 50 s from the command line in three runs, with
  4020 MB of memory budgeted; the peak itself is not measured. That is one
  machine's figure, not a promise.

## 1. Open and inspect a photo

Use **Open photo…** (`Ctrl+O`), drag and drop, or **Open folder…**. The library
is read-only: AutoShade stores develop state separately and never rewrites the
source RAW. The viewer applies the photo's orientation before crop and mask
geometry, so every tool works in the displayed frame. A rotation Lightroom
holds for the photo arrives with its `.xmp` when you read that in, and a turn
made here reaches Lightroom in the `.xmp` you export. The neutral view
is AutoShade's own conversion, not the camera JPEG; histogram and clipping
information are computed from the decoded image and also feed the AI verifier.
The develop starts from a **camera-matched base look**: a tone curve read off
the camera's own embedded preview, block by block, so the neutral develop
looks like the camera's JPEG rather than a flat conversion. Since v1.6.0 that
estimate is made on block means of the two pictures, and a photo saved by an
earlier version gets the current estimate the first time it is opened — here,
in batch export, in the web UI or with `apply` — and a toast says so; a photo
saved with no base look keeps none. A Lightroom sidecar you read in starts from
the same camera base look; the camera profile it names is colour data, read
from the Camera Raw install on this computer like a lens profile, and never
changes how a control behaves (v1.17.0).

**An .xmp beside the photo.** AutoShade keeps its own record of your edits
and treats a `.xmp` as another program's file: it reads one only when you say
so, and writes one only when you export it. When you open a RAW in the
Landscape or Portraits workspace and a `.xmp` holding adjustments sits beside
it — Lightroom's, usually — the photo opens as AutoShade last saved it, or
untouched if it never did, and a question asks whether to read those
adjustments in. A RAW that carries adjustments another program wrote into the
file itself, as a DNG can, is asked about the same way when nothing sits
beside it and nothing is saved for it. **Read them in** puts the adjustments
on the canvas as one step you can undo; nothing is saved until you press
`Ctrl+S`. **Don't read** leaves the photo as it is. Either answer is
remembered for that file, so you are asked again only when the file changes.
A file older than your own last save or reset of the photo is not asked
about, and neither is a `.xmp` AutoShade exported. On a variant that is an
AI-generated image the adjustments are read onto the **▣ Original** variant
instead, because a `.xmp` describes the photo itself. Normal mode never asks;
**Import adjustments from an .xmp…** in the Export section reads any `.xmp`
in whenever you want.

The **library** column on the left shows the open folder. Under its title
stand the folder's name and its photo count (hover the line for the full
path), with **Open folder…** at the top right, and under those one row per
photo: its name, and beneath the name the file's format when it is not a RAW
(JPG, PNG, TIF) and **● edited** when the photo has adjustments saved in
AutoShade (hover the mark and it says so). A `.xmp` beside the photo does not
light it, and it goes out when you reset the photo and save.
Click a row to open that photo; `Ctrl`/`⌘`+click picks several, and
each picked row says **✓ selected**. Above the list are the batch buttons, two
to a row. **Copy recipe** takes the open photo's develop; **Paste (n)** writes
it into the develop of each of the n picked photos and renders nothing — tick
**Paste crop / straighten too** to carry the crop as well, which is off by
default because a composition rarely suits another photo; **Render (n)**
exports each picked photo by its own saved develop with the Export section's
settings; **Deselect** unpicks them all. A button that cannot run yet is
greyed in its place and says under the pointer what it is waiting for, so
these rows keep one height whatever is copied or picked and the list never
moves while you pick from it. Normal mode has no
batch buttons (its Save group applies a look to the folder). The column opens
240 px wide and keeps the width you drag it to, from 240 px up to the width at
which its button rows reach the 420 px ceiling; nothing in it ever changes
that width.

## 2. Develop the image

The Develop panel exposes white balance, exposure and tonal controls, RGB point
curves, HSL, color grading, texture, clarity, dehaze, noise reduction,
sharpening, vignette, crop, and lens-related settings, rendered through the
same engine as `autoshade apply`.

A card with two layers, one an AI made and one of your own, shows two buttons
right under the **Develop** title (in Portraits, under **Portraits**):
**Manual layer** and **Base layer**. They choose which layer you are adjusting.
A card with one layer shows one button instead, **Edit on top of this look**,
when it carries a fill or a colour field, or is a reverse-fit card whose
sliders, curves or masks hold something. See
[Manual layer and base layer](#manual-layer-and-base-layer).

On a photo that is slow to redraw — a large canvas, many masks, a colour field
— the canvas follows a slider with a quick, slightly soft draft while you drag,
and replaces it with the full-quality picture a moment after you stop. The
draft is only what you look at while your hand moves: a card's thumbnail, the
saved develop and every export are made from the full picture. A photo that
redraws quickly is never drawn in drafts.

Every slider in the **Effects** fold renders since v1.5.0 too. The post-crop
vignette is centred on the **crop**, not on the frame — that is the whole point
of its name — with Midpoint placing the falloff, Feather softening it,
Roundness running from a rounded rectangle through the crop's own ellipse to a
circle, and three Styles:
Highlight Priority spares bright pixels channel by channel (and can shift their
colour), Colour Priority spares them by the pixel's brightness (and cannot),
Paint Overlay simply mixes toward black or white. Grain is sized in pixels of
the full-resolution photo like the Detail radii, and it is the same grain every
time you export — never a fresh sprinkle of random noise. These nine are
AutoShade's own readings of operators Adobe has not published; Lightroom
draws its own version of each from the same sidecar values.

Every slider in the **Detail** fold renders since v1.5.0: Sharpening with its
radius, detail and masking, and both noise reductions with their detail,
contrast and smoothness (before, eight of them only reached the Lightroom
sidecar). The radii are measured in pixels of the
full-resolution photo, so the canvas shows them the way the export looks once
it is shrunk to the canvas: a 1-pixel sharpening radius on a 61 MP frame is
subtle on screen and plain in the exported file. A slider whose sidecar default is not zero (radius 1.0, sharpen detail 25, the noise detail and
smoothness sliders 50) shows that default until you move it; setting it to 0
writes a real 0 to the sidecar. Since v1.6.0 the Sharpening amount is one of
them, with a default that depends on the kind of file — 40 on a
RAW, 0 on a JPEG or TIFF, the value a sidecar's missing amount stands for — so
a RAW you never sharpened here is sharpened at 40, a sidecar that says nothing about the
amount lets Lightroom keep its own, and dragging the slider to 0 on a RAW is a
real 0. Since v1.6.5 the Sharpening slider follows a calibrated law: light
edges and star cores lift, the dark ring around a bright star deepens with
the star and no further, and deep shadows are left alone. Radius, Detail and
Masking beyond their defaults are the law's own extension. The two noise
reductions are AutoShade's own, built from what Adobe documents about each
slider.

The **Lens** fold finishes the set since v1.5.0. **Remove chromatic
aberration** used to be carried to the sidecar and nothing else — it is an
instruction, not a number, so rendering it means running the solver it names:
AutoShade measures this frame's own red-to-green and blue-to-green
magnification error and adds the answer to the manual Red/Cyan and Blue/Yellow
sliders, in their own units, so a preview and the export agree and you can see
what it decided. **Defringe** renders too, with its purple and green Amounts
and the four hue sliders that set which hues each one acts on: where a
high-contrast edge carries one of those hues, the fringe loses its colour and
keeps its brightness, so a purple subject that is not on an edge is never
touched. Adobe has never published what its 0–100 hue numbers mean in degrees,
so that mapping is AutoShade's own — its defaults (30/70 purple, 40/60 green)
land on the violet-to-magenta and the narrow green a fast lens really fringes
with. A hue window on its own corrects nothing until its Amount is above 0.

The same fold gained Lightroom's two **profile correction strengths**
(Distortion amount and Vignetting amount, 0–200 with 100 meaning "exactly what
the profile says" and 0 switching that component off). They scale whichever
profile this photo has — and since v1.5.0 that can be an **Adobe `.lcp`** read
from the Camera Raw profiles installed on this machine. AutoShade never bundles
or redistributes Adobe's profiles; it reads the ones already on the computer.
A camera's own in-RAW distortion and chromatic-aberration data outrank the
profile's; the vignetting is the installed profile's whenever there is one for
the lens, and the camera's own only when there is not (v1.17.0). A body with
neither renders with no profile correction, exactly as before. If a Lightroom
sidecar says the lens correction was switched off, AutoShade switches the
profile's vignetting and distortion off too, so the canvas draws what the
sidecar records, and so masks and the pixels beside them are in the same frame; the camera's own
chromatic-aberration correction stays on, because Lightroom keeps it on with
the profile off (v1.17.0). A sidecar AutoShade itself wrote is read by what it
carries while its lens keys are as AutoShade wrote them (v1.17.1): those keys
may be the older Lightroom sidecar's that the export merged into, so the
develop's own lens profile is used; change the lens switch in Lightroom and
the change is obeyed. Since v1.18.0 the export writes the lens switch itself —
on while the develop renders the lens profile's distortion or vignetting
correction, off when it carries the profile with both switched off — because
Lightroom places every mask in the frame its own switch names: merged over a
Lightroom sidecar that had the switch off, the photo and its masks were drawn
without the correction the develop had rendered. When the photo has an Adobe
lens profile, Lightroom corrects the vignetting with that profile rather than
with the camera data this app uses, so the sidecar's `asr:NotCarried` line
names the vignetting as this engine's; without one it names the whole lens
correction, as before. The manual Distortion, Vignetting and CA sliders are
not the profile and are never touched by that switch.

A strength set away from 100 changes what the sidecar says about the profile
(v1.17.0): Lightroom only honours a strength for a profile the sidecar names,
so the export names the installed Adobe profile (crs:LensProfileName and its
file name) under Lightroom's default lens setup, which keeps the camera's
chromatic-aberration correction as the canvas does. Only when that correction
is switched off in AutoShade does the export say Custom, the setup under which
Lightroom draws none. Back at 100 nothing about the
profile is written and a Lightroom sidecar keeps its own setup. With no Adobe
profile for the lens on this computer there is nothing to name; the export then
says the strength is not carried, because Lightroom would draw it at 100.
Reading a sidecar in follows the same rule: a strength in a document that names no
profile is read as 100, which is what Lightroom draws from it.

The Lens header's ● stays unlit for both profiles enabled from the camera's
calibration and profiles switched off by the imported Lightroom sidecar.
Changing a profile toggle from that open state or a manual correction
(including either profile strength) lights it.

The **Transform** fold used to show Lightroom's perspective values and say we
did not touch them. Since v1.5.0 it moves pixels. Vertical and Horizontal are
the two keystones — the shape a building takes when the camera is tilted up or
sideways — with Rotate, Scale, Aspect and the two Offsets beside them, and they
run as one step after the lens correction and before the straighten, so masks
and brushes stay on what they were painted on. Scale runs from 50 to 150; a smaller or larger number in a hand-edited file
is read as the nearest end of that range.

Adobe has never published what a Transform slider does, so AutoShade worked
it out: fifteen test photographs were edited one slider at a time, and each
compared against its own untouched version. Scale, Rotate, Aspect and the two
Offsets are exact moves. The two keystones correct the shape; one part is not
modelled — a slight stretch along the axis you are correcting, whose amount
depends on the LENS — so the same keystone value opened in Lightroom can frame
a touch tighter on a long lens and a touch looser on a wide one.

**Upright** is the dropdown above them, and it is the honest half of that
sentence. Lightroom does not publish how its Upright solver works, but it DOES
write the answer into the sidecar — one matrix per mode — so on a photo you
corrected in Lightroom, once you have read its `.xmp` in, AutoShade applies
the matrix the sidecar stores, digit for digit. The panel says so while it is doing it. On a photo Lightroom
never corrected, picking a mode here runs AutoShade's own solver instead: it
reads the picture's long straight edges, finds where they would meet, and
builds the turn that sends them parallel again — Level straightens, Vertical
stands the verticals up, Full does both, Auto is a gentler Full. A photo with
no strong lines gets no correction rather than a guess. Guided is the one mode
AutoShade cannot solve: it needs the guide lines you draw in Lightroom, and
those are not in the sidecar in any form, so only the matrix Lightroom already
wrote can be rendered.

A perspective correction can leave empty corners. Lightroom has a **Constrain
crop** switch for that, and AutoShade now obeys it: off (which is what every
Lightroom file in a real library says) the empty corners show and your own crop
is what removes them; on, the crop shrinks about its
own centre — keeping its aspect ratio — until it sits inside the corrected
frame. An Upright correction leaves no corners to fill: the matrix the sidecar stores
already covers the frame, and AutoShade's own solver scales its answer to cover
the frame too.

Under those controls the fold now names the **profile** this photo is developed
through. Lightroom writes two: a camera profile (「Adobe Standard」 and the
like, a file Adobe installed on your machine) and, above it, a creative profile
— 「Adobe Color」 on almost every photo Lightroom has touched, or 「Adobe
Landscape」, 「Adobe Monochrome」 and the rest if you picked one. Since v1.5.0
AutoShade reads both and develops through them, so a photo opens with the
profile it was edited under rather than flatter.

Both rows are read-only. A creative profile has two halves: a baked tone
curve with a few baked sliders, and a creative colour table. Since v1.17.0 a
profile is colour data: AutoShade renders the colour table — read from Adobe's
own Camera Raw install on your machine, and checked against the name the
sidecar gives it — and not the baked tone curve and sliders; a monochrome
profile still renders black and white. The fold says under the profile's name
which half renders, and says so too when the table cannot be (Camera Raw is not
installed, the profile scales its Look below 100 %, or the table is one of
Adobe's RGB tables).

The **Curves** fold holds Lightroom's **parametric curve** too since v1.5.0:
Highlights, Lights, Darks and Shadows sliders (±100) under the point curve, then
the three splits that set where those regions meet. The point curve is applied on top of it, and both go into the `.xmp` you export. A split cannot pass
its neighbours, and moving a split changes nothing until a region slider moves.

The **Color Mixer (HSL)** fold holds the full Color Mixer since
v1.5.0. **Black & White** at the top of the fold develops the photo to grey and
swaps the eight colour bands for the **B&W mix**, where each band decides how
light the greys that came from that colour turn; colour grading still tints the
result, which is how a split-toned black and white is made. A photo whose
creative profile is a monochrome one — 「Adobe Monochrome」 and its relatives —
develops to grey with this switch still off, because the profile's own
black-and-white switch is what made it black and white. Below the mixer,
**Point Color** adds one swatch per colour you want to move on its own: click
「💧 Pick a color」, then click that colour in the image, and the swatch appears
with its own Hue, Saturation, Luminance and **Range** sliders — Range widens or
narrows how much of the neighbouring colour it takes with it. A spot that is
almost grey makes no swatch, because no swatch could move it. Swatches you made
in Lightroom arrive when you read the photo's `.xmp` in and go back in the
`.xmp` you export; a Lightroom file with no swatches keeps its empty block
exactly as Lightroom wrote it.

The **Calibration** fold holds the shadows tint and each primary's hue and
saturation. These seven are the FIRST thing applied to
the photo, so they move the colours every other section then works on — a
Lightroom photo usually arrives with values already in them, and they used to
be shown here without a way to change them.

The **HDR & SDR** fold sits beside Export, because that is what it governs. If
a photo was edited in Lightroom's HDR mode, its brightest stops sit ABOVE white
rather than clipped at it, and **Headroom (stops)** is how many. AutoShade only
ever writes SDR files, so what it renders is the SDR rendition, shaped by the seven sliders under it — Blend,
Brightness, Contrast, Highlights, Shadows, Whites, Clarity. **Blend** is how
much of the headroom reaches that rendition: −100 ignores it entirely, 0 is the
headroom the sidecar states, +100 is twice as many stops of it.

Those seven only render while **HDR edit mode** is ticked, as the sidecar's
own switch says — so a value left over from
an HDR session you later abandoned cannot quietly re-tone the photo. The values
are still kept, still written to the `.xmp` you export, and the fold still shows its
● so nothing a file holds is invisible.

The shoulder AutoShade rolls the headroom off with was calibrated on a test
photograph edited in HDR mode for that purpose, rather than reasoned about.

**🤖 AI Denoise now** in the Detail fold denoises the active card's pixels at
full resolution and lands the result as a new **◈ Denoised negative** card
carrying that card's develop; the card you started from keeps its pixels, and
there is no working-copy tier and no **Full-res** checkbox any more. A RAW is
denoised on its sensor mosaic, before demosaic: the sidecar measures the
frame's own noise model (variance = a·signal + b, per colour plane) and runs a
non-blind network on the packed colour triplets under a variance-stabilising
transform, which is what keeps the texture — against ground truth on a 61 MP
frame at its measured ISO-640 noise it scored 3.2–4.9 dB above the previous
SCUNet path, and 3.1–5.9 dB on the most detailed blocks
(`scripts/denoise_bench.py`). Since v1.5.0 the network is **AutoShade's own**:
the same architecture, trained for this pipeline on real noisy/clean pairs and
synthetic sensor noise instead of the general-purpose weights it started from.
The network now receives the honest measured noise level — measured across
the frame, not only by brightness. Noise is not the same everywhere in a
picture: on the wide-angle star frames measured it rose toward the corners,
and a night frame's dark foreground held less than a brightness-only model
predicts. Told one level for all of it, the denoiser
smoothed the middle of a star frame flat and left its sides half-cleaned. It
now measures how the noise varies over the picture and cleans every part by
its own amount. The old 0.78 sigma
scale left different amounts of grain at different ISOs; grain now comes back
explicitly from this frame's removed residual. The map into the model's range
still comes from the noise model, preserving the v1.4.1 highlight guards.
Isolated hot pixels stronger than 20 σ are mapped out of every RAW develop,
with or without AI denoise, before anything else reads the sensor data. A hot
pixel is a defect of the sensor rather than noise, so it no longer waits for
AI denoise to be switched on. The noise is judged where the pixel stands —
its own neighbourhood's, when that is brighter or rougher than the area
around it — a pixel in texture or on a blown highlight is left alone, and so
is one whose neighbours — all eight — show any light of their own: stars,
lights and highlights stay as they are. On the three long-exposure night
frames measured this changed 0.010 % of the picture or less; on six
ordinary daytime and dusk frames it mapped 0 to 6 sensor pixels, and a frame
without such pixels renders exactly as before. One limit is known: a point of pure-colour
light no wider than one sensor pixel on flat dark ground — single dots of a
distant red LED sign — cannot be told from a defect in one exposure and loses
that pixel. Only sensors with an ordinary 2×2 Bayer mosaic are mapped.
The fold's **AI denoise strength** starts at 71% for a RAW: higher is cleaner,
lower returns more of the frame's own luminance grain after demosaic, in
linear light. Every positive strength keeps the clean colour; exactly 0%
leaves the input untouched without running the model. 100% keeps the network's
complete output.
A baked PNG/TIFF/JPEG still uses SCUNet, its separate default is 50%, and its
colour-noise removal is complete from 50% up. The Export fold has its own dial;
both folds remember RAW and baked choices separately. On the first launch in
preferences era 2, old RAW choices reset once to the new default, with both old
percentages in the startup status; old shared values remain the baked choices,
and choices saved in era 2 survive later launches. While a ◈ card exists its
master is
the photo's negative: a later Reimagine sends it, and a Reverse-fit is solved
on it and lands on it (section 4).

Buttons follow one vocabulary: the gold button in a group is its main action
(Export on the toolbar, AI Analyze, Reverse-fit recipe, Apply in a brush
session, Save settings), icon-only buttons are squares as tall as the text
buttons beside them, and rows of equal actions in the side panels sit in
aligned columns. The other inputs follow the same grid: a dropdown with its
name in front runs to the row's right edge, a text field stands as tall as
the buttons beside it, a checkbox is a square box and a radio button a round
one, and a hint longer than its field ends in “…” (hover the empty field to
read all of it). The controls panel keeps the width you drag it to — opening
a fold never widens it — between 320 px and the width at which its column is
the prompt fields' 420 px readable ceiling, so every row and fold ends on the
same right edge. Dragging its edge changes how wide the rows are and never
where they stand: no row moves onto another line or changes height, so
nothing under it moves — the colour wheels, the curve editor and the notes
keep the size they have at the narrowest width. The toolbar starts with the app mark and the mode's name,
then Open photo… and Reset, Undo and Redo, and the two turns; at its right
end stand the Compare / Single switch, **Save develop** and **Export** (its ▾
exports once to a path you pick), and the ⚙ and ⌨ buttons. On a narrow window
the groups wrap onto a second line. On Windows the toolbar is also the window's title bar: drag
its empty space to move the window, double-click it to maximize, and use the
minimize / maximize / close buttons at its right end; the window's edges
resize it. A slider is laid out with its name on the left and
its value on the right of one line, a thin rail the width of the column under
them; double-click or right-click the rail or the name to reset it, hover it
and press ↑/↓ to nudge it, or click the value to type one. **Color Grading**
is drawn as colour wheels: **3-way** shows the midtone wheel over
the shadow and highlight wheels, **Global** one wheel for the whole picture;
the angle is the hue, the distance from the centre the saturation, Shift
drags finely and a double-click returns a wheel to neutral, with each region's
Luminance under its wheel and Blending / Balance under all three. **Lens
Blur** blurs a photo by distance, as a wide-open lens would: **🤖 Estimate
depth** runs a local depth model (MoGe-2; the first run downloads about 1.3 GB)
over the photo, then **🎯 Pick focus** and a click on the image choose what
stays sharp — everything nearer and farther blurs by how far it is from that
distance, more the farther. **Blur amount** sets the strongest blur and
**Focus range** how deep the sharp zone is; 👁 mutes it and 🗑 removes it. The
blur renders on the canvas and in every export from this app, but a Lightroom
sidecar has no place for it, so **Export .xmp beside the photo** names it; it
is not pasted onto other photos (each needs its own depth), and a photo with a
lens blur cannot be rotated until it is removed. The side panel
reads in three levels: a
panel title (**AI generation & reverse-fit**, **AI analysis & auto develop**,
Develop, Retouch) in large type over a short gold rule, group
heads as small spaced grey captions (in Develop, **Tone & Colour** and **Detail
& Lens**), and the folds under them, each opened by a
chevron and drawn as a card while open; groups are set apart
by space rather than lines. A glyph in front of a label always means
the same thing —
🤖 an AI verb, ✓ finish, ✕ cancel, ＋ add, ↺ reset, 🗂 a folder, 🖌 paint, 💧
pick from the image.

**Save develop** (`Ctrl+S`) saves the photo's develop — its adjustments, its
variants and the link to any retouched image — in the per-user develop store
(`%LOCALAPPDATA%\autoshade` on Windows), and the status line says **develop
saved**. Nothing is written beside the photo, and no `.xmp` is written
anywhere. On a photo you have not changed, `Ctrl+S` says there is nothing to
save and saves nothing; once **Reset** has left no adjustment on it (on a card
with two layers, on either layer) and it has no other card, it clears what was
saved and says so, and the photo's **● edited** mark in the library goes out. A
saved develop this version could not read is kept under **Versions** first. A `.xmp` an earlier
version of AutoShade kept inside the develop store is removed by the next
save: your adjustments are in the develop itself.
Upgrading from Autoshop v1.1.0 or earlier moves the old
`%LOCALAPPDATA%\autoshop` folder there on first launch, in one step, and says
so; if a folder of the new name already exists nothing is moved or merged and
the app says that instead. A settings file still named `autoshop.local.json`
keeps being read until the next time settings are saved.

To give a photo's adjustments to Lightroom, choose **Export .xmp beside the
photo** in the Export section. It writes the adjustments of the variant on the
canvas as they are at that moment — changes you have not saved included — as
a `.xmp` in the photo's own folder, where Lightroom reads it. A `.xmp` already
there (Lightroom's own, for instance) is never replaced by one click: the
button says so and asks for a second click, and the file that replaces it
keeps whatever in the old one AutoShade does not model. When Lightroom gets no
slider, curve or mask from the develop (an untouched base layer under a manual
layer or a fill), the message adds that the slider and curve adjustments in
that file go back to neutral.
The button is off for
a photo that is not a camera RAW and for a variant on AI-generated pixels
(✨ / ✎), whose look no `.xmp` can carry; a variant with no adjustments has
nothing to export, and the click says that. Of a card with two layers,
Lightroom gets the base layer
([Lightroom and XMP interoperability](#lightroom-and-xmp-interoperability)). That click is also the one moment
AutoShade says what the `.xmp` cannot carry (a manual layer that changes the
picture, bitmap masks, a lens blur, the camera base curve and the like; the
develop AutoShade saved keeps all of it).
Saving and an AI analysis say nothing about Lightroom: you did not ask for a
Lightroom file then. A loss you can act on, such as one of your own masks, also
raises a red notice; the camera base curve and lens profile that every RAW
gets on opening are named quietly on the status line.

**Import adjustments from an .xmp…**, the button under it, reads any `.xmp`
you pick — Lightroom or Camera Raw settings — onto the canvas as one step you
can undo, and `Ctrl+S` saves it. It is the same reading-in the question on
opening offers, for a file anywhere on disk. An `.xmp` AutoShade exported from
a card with two layers brings both back and opens on the manual layer.

### Plug-ins

The **Plug-ins** section, in Landscape, Normal and Portraits, lists effects
you can switch on for a photo. Three come with the app:

- **Highlight glow**: bright parts give off a soft glow or streaks. You choose
  which brightness and which colours glow, and can tint the light.
- **Light beams**: light streams out from a point you place on the photo.
- **Star streaks**: small bright lights grow long thin rays.

The tools the [Workshop](#workshop-mode) made for you are listed here too. Each
has its own switch. Switch one on and its sliders appear and the
photo is drawn with it; switch it off and the photo is drawn without it, with
the sliders remembered. Double-click a slider to put it back; **↺** puts them
all back.

- **Presets.** The list on top holds ready-made settings; **＋** keeps the
  sliders as they stand under a name of yours, **🗑** deletes the one chosen.
  The ones a plug-in came with cannot be deleted.
- **👁** shows only the part of the photo the plug-in works from, where it
  offers that. It is a view: an export never has it.
- **A colour** can be picked on the rainbow strip, or with **💧** by clicking
  the photo.
- **A strip with two edges** says which brightness or which hues the plug-in
  works from. Drag an edge, or the middle to move it all; the marks above make
  each edge softer; double-click resets. **💧** takes the hues from the photo.
- **🎯 Place on the photo**, on a plug-in that works from a point such as a
  light: click or drag on the photo to put it there. Its sliders reach past the
  photo's edges.
- **↻** appears when the Workshop has another version of the plug-in than this
  photo: it takes that one and keeps the sliders both have.
- **🖌 Paint area** limits the plug-in to what you paint; **Invert** turns that
  around, **🗑** gives it the whole photo again. Normal mode has no brush.

- **A plug-in belongs to the photo.** It is saved with the photo's
  adjustments, drawn over both layers, and kept even if you delete the tool
  later. One photo takes up to 8.
- **Reverse-fit uses the ones that are on.** It looks for the slider values of the
  ones that are on that bring the photo closest to the target, and switches a
  plug-in off when it brings the parts it changes no closer; that can take a
  second solve. Tick **Pick plug-ins automatically** in the Reverse-fit fold
  (off by default) and it also switches on any installed plug-in, yours
  included, when the target is this photo with that light on it; one you
  switched off on this photo stays off. Local corrections can take its place.
- **AI Analyze and AI adjust** may move the sliders of the ones that are on,
  and never touch one that is off.
- Lightroom cannot draw them, so an exported `.xmp` leaves them out.

### Manual layer and base layer

A card can hold two layers. The **base layer** is what an AI made: the look a
reverse fit worked out, or a generative fill together with the adjustments it
was made over. The **manual layer** is your own develop, applied to the
finished picture of the base layer. So your sliders always have the last word:
Saturation at −100 turns a reverse-fitted photo black and white, and Exposure
brightens a filled-in area along with the rest of the photo.

**When a card has two.** A reverse fit lands as a base layer with an empty
manual layer over it (a fit that found nothing to match leaves one layer). A
generative fill gives its card the same two layers:
the adjustments the card already had go into the base layer with the fill, and
the manual layer starts empty. The picture does not change when a card gets
its second layer. A photo with neither has one develop and shows no buttons.

**Choosing a layer.** **Manual layer** and **Base layer**, under the
**Develop** title, say which one you are adjusting, and the line below them
says what your changes act on. Each layer has its own sliders, curves and
masks, and the base layer stays fully adjustable. Switching leaves the picture
as it is and is one step you can undo; while a job is running it is refused,
and a message says so. The card reopens on the layer it was saved in.

**Reset** on the toolbar names the layer it resets. **Reset manual layer**
takes off your own adjustments and leaves everything else. **Reset base
layer** takes the base layer back to the photo as it first opened, and clears
the fills, the crop and the other settings the layers share; the manual layer
stays, and so does a turn of the photo.

**What the layers share.** A card has one crop, straighten and Transform, one
set of lens corrections, one colour noise reduction, one vignette and grain,
one lens blur and one set of HDR & SDR settings. They belong to the card,
whichever layer you are on. The capture sharpening a RAW starts with (40) is
in the base layer, so **Sharpening** on the manual layer starts at 0.

**What the manual layer cannot do.** It works on the finished picture, so it
cannot bring back highlight or shadow detail the base layer has already
clipped to white or black. Recover that on the base layer.

**Cards with one layer.** A card saved by v1.19.3 or earlier opens with the
picture and the one layer it was saved with. When it is a **◭ Reverse-fit**
card with a slider, a curve or a mask moved, or carries a fill or a colour field, one button stands
where the two would be: **Edit on top of this look** puts the current develop
into a base layer and starts an empty manual layer over it. The picture does
not change. A fit made on the command line has one layer too.

**In the rest of the app.** A version, **Paste** and the copy onto the
**▣ Original** card take both layers along. **🤖 AI adjust** changes the layer
you are adjusting and leaves the other as it is. **AI Analyze**, a one-click
look and **✨ AI portrait look** start again from the photo and replace both.
Normal mode and the Workshop draw both layers and always adjust the manual one;
undo there takes back the last change and passes over a switch of layers made
elsewhere. What the base layer applies stays: asked for no sharpening, the
Workshop turns off the manual layer's and says what the base layer keeps, which
you change on the **Base layer** in Landscape or Portraits.
The browser draws both too, and adjusts the layer the card was saved on; its
**Reset** clears both.

## 3. Add local masks

Open **Local Masks**, create a mask, then adjust the sliders inside that mask.
Shapes can be combined with Add, Subtract, or Intersect and can carry luminance
or color range restrictions. Linear, radial, brush and AI components export
that composition to Lightroom. Bitmap components remain a named export loss;
the component Invert control complements its shape before composition.
A mask made of several shapes lists them as numbered parts: click one to
redraw, feather, rotate or flip it, or delete any part with its 🗑.

- **Linear gradient:** choose **＋ Linear**, then drag from the fully
  affected side toward the unaffected side; the shipped falloff eases softly at
  both handles. Hold `Shift` to lock an axis.
- **Radial gradient:** choose **＋ Radial**, drag the ellipse, then
  position, rotate, and feather it.
- **Brush:** choose **🖌 Brush** and paint. Use Erase to subtract, `[` and `]`
  to change brush size, and **Apply** to bake the stroke into a bitmap alpha.
- **🤖 Select subject:** runs local BiRefNet, with a named U²-Net fallback when
  the preferred backend cannot run.
- **🤖 Select sky:** runs local OneFormer ADE20K sky segmentation.
- **Point-prompted object:** imported object intent and ordered positive click
  gestures are re-derived locally with SAM 2.1.

AI mask rasters are cached with backend provenance, so a better backend forces
an honest re-derivation instead of presenting an older alpha as its result.

**Mask edges along a silhouette (v1.18.0).** A subject, sky or brush mask has
a soft edge a few pixels wide. Where that edge lies on an edge in the picture
— a ridge against the sky — each pixel under it takes the mask's adjustment
by how much of its light comes from the masked side, read from the picture
itself: under the edge of a foreground mask a pixel as bright as the sky is
left alone and one as dark as the foreground is adjusted in full. Lifting a
dark foreground, or darkening a bright sky, therefore leaves no bright line
along the ridge. Nothing else changes: a feather wider than about six pixels
of the mask's own resolution, a linear or radial gradient, and an edge over
even content — or content too noisy to tell its two sides apart — are
weighed by coverage, and so are a mask's Clarity, Texture, Sharpness and
Noise at every pixel. The red overlay shows coverage.

A selected mask's sliders come in Lightroom's groups — **Tone**, **Detail**,
**Color**, then the mask's own **Curve**; **Hue shift** turns colours by
±30° at ±100, and Moiré and Defringe are not rendered.
**Temp shift** and **Tint shift** warm or cool, and move toward magenta or
green, inside the mask only: relative moves around a fixed point, not
Kelvin (the tooltip says what the Temp on the slider is worth in Kelvin).
From v1.18.4 they reach about twice as far as they did. A
photo saved before that looks exactly as it was saved: when it is opened its
numbers are restated on the stronger scale, so its sliders read smaller —
Temp a little over half the old number, Tint half — and an .xmp exported
for it carries those smaller numbers. A restated number is shown as it is
(48 reads 25.6) and stays so until you move the slider, which then lands on
whole numbers as before. An .xmp that AutoShade wrote — v1.3.1 or later,
every one that carries the whole develop — imports to the picture it was
exported with: the numbers an older version wrote are restated the same way.
A mask Temp or Tint set in Lightroom is read at the number it states, so it
reaches about twice as far here as it did in earlier versions; so is one in
an .xmp written before v1.3.1, which carries Lightroom's settings and nothing
else. The one exception is a mask the reverse fit recoloured, in an .xmp
from v1.18.3 or earlier: such a file does not always say which of that mask's
numbers were set in Lightroom, and its Temp and Tint are then restated like
the older version's.
The **Color** group holds
**Saturation**, **Hue shift**, **Temp shift**, **Tint shift** and, since
v1.17.0, **Color tint** with its **Color tint hue** (Lightroom's mask
「颜色」 swatch, 「颜色染色」 in the Chinese interface): it shifts every colour
inside the mask, neutral and coloured alike, toward one hue — most in the
midtones, never brighter or darker. That is how a sky mask with a
blue swatch tints a sky and its white clouds together, where **Hue shift**
turns colours by an angle and the temperature pair warms or cools. The hue is
on Lightroom's own 0–360 wheel and does nothing while **Color tint** is 0.
The tint law was calibrated at seven hues around the wheel (0, 60, 120,
180, 210, 240 and 300); hues between them are interpolated on the same
wheel. The reverse fit can solve it: a sky whose target was made with a swatch now
comes back as one tint read from the sky and its clouds at once.

## 4. Use versions and variants

A variant is one card for the same photo: **▣ Original**, **✨ AI generated**,
**✎ Edited AI image**, **◭ Reverse-fit**, **◈ Denoised negative**, or
**▦ Stacked**. Each card combines its own base
pixels with one develop. The cards live in the strip under the canvas, and
only there: click a card to switch to it, and the active card carries its
**＋** (save as version), **▣** (copy its develop onto the Original card) and
**✕** (delete it — every card but the photo's one Original can be deleted).
`Ctrl+S` saves every card in the strip together.
Switching cards is navigation, not an edit; reopening returns to the card that
was active at the last save, not the last card viewed, and every card comes back
as the kind it was made as. A card whose saved master cannot be found keeps its
kind and its link to that master, and the canvas shows the photo without it
until the file is back. A photo that an earlier version saved with a second
**▣ Original** card is tidied once when it opens (a message says what changed;
`Ctrl+S` keeps it): a card whose master is a denoise or a stack master gets its
kind back, an empty copy of the Original is removed, and any other second
Original card stays and can be deleted.

A **✨ AI generated** card is the generated image itself and never changes:
the first slider you move, paste, version load, AI analysis or in-place retouch
on it continues on a new **✎ Edited AI image** card right beside it, on the
same pixels, and the ✨ card stays pristine (a toast says so; hovering the ✨
label says it before you try). Undo, zoom and tools carry over — only the card
under the canvas changed. Editing an ✎ card edits that card. Both kinds save
their develop with `Ctrl+S`, and neither can be exported as a `.xmp` (no
sidecar can reproduce generated pixels). The camera's own lens corrections are
not applied to either, and the **Lens** fold says so where their switches
would be. A photo saved by an earlier version with edits on
its ✨ card opens split into ✨ + ✎ once, as unsaved work, and `Ctrl+S` keeps it
that way.

### Stack several frames into one negative

Photographers shoot several frames of one scene for four reasons, and the
**Stack** section of the Develop panel merges them for all four. The card you
are standing on is the **reference** — the result keeps its framing and its
exposure — and the frames you pick join it. Pick the merge, then
**▦ Stack with other frames…**:

* **HDR merge** — an exposure bracket into one frame that holds the whole
  range. It measures each frame's exposure *from the pixels* rather than from
  metadata, divides it back out, and weights each sample by how trustworthy it
  is as a measurement, so a clipped highlight stops counting. The stops it
  recovers above the reference frame's white are handed to the **HDR & SDR**
  section, which arrives switched on with that much room — without it the
  recovered highlights would be in the file and nothing would show them.
* **Exposure fusion** — the same bracket with no HDR in between, blended
  band by band from wherever each frame looks best (detail, colour and
  exposure decide). A finished picture rather than data: no headroom can be
  read back out of it, and none is claimed.
* **Focus stack** — a focus sweep into one frame sharp throughout, each band
  taken from the frame that resolved it.
* **Noise stack** — repeated frames of a still scene averaged in linear light,
  with the readings that disagree withdrawn, so the signal adds, the noise does
  not, and somebody who walked through one frame is gone.

Handheld frames are aligned first: a global affine (shift, rotation, scale and
the breathing a zoom does between frames) refined by a local pass for a subject
that moved on its own. Tick **Shot on a tripod** to skip it: on frames that
really are registered there is nothing for the alignment to find, and looking
costs a little. Measured on a five-frame noise stack, the grain fell by 2.03×
with the alignment skipped and 1.97× with it running. The frames must all be
the same size; the merge runs at full resolution.

The result lands as a new **▦ Stacked** card carrying the develop you ran it
from, and the frame you started from keeps its own pixels. While a ▦ card
exists it *is* the negative: reverse-fit and reimagine read its master, and so
does a further stack. Its status line reports how far the aligner had to move
the worst frame, how much of the frame no source could cover, and — for an HDR
merge — the stops it recovered. A `.xmp` from it carries the sliders only; the
merged pixels live in its 16-bit master in the masters folder (Settings → Folders →
**Develop store** names it and opens it).

In the browser the same four merges are in the **Stack** panel beside Heal.
There is no variant strip there, so the merged master joins the session chain
the way a heal does: every later develop, export and download follows it, and
`Save` records it for reopening. On the command line it is `autoshade stack`.

A version is a numbered snapshot of one card's develop at one moment. The
**Versions** section of the Develop panel (under **Versions & Export**) lists
the photo's versions and nothing else: one line says what a version is, **＋ Save
as version** makes one from the active card (the ＋ on the strip's active card
does the same), and each row reads `v<N>`, its name (click it to name the
version), then **Load** and 🗑 at the row's right end. When the photo has more
than one card, each row says under its name which card it was saved from, and
**Only versions saved from this variant** hides the others (the count of hidden
rows is shown). A version made automatically says **auto-archived**.
**＋ Save as version** writes `v<N>.recipe.json`, frozen `v<N>.mask-*.png`
rasters, and `.version-meta.json` provenance (`from_kind`/`from_id`, name, and
`user` or `auto` origin). Loading a version replaces the active card's canvas
as one undo step. Deleting one cannot be undone, and its number is not used
again. `auto` versions are snapshots made by the backup gate before it replaces
a saved develop. A saved develop this version cannot read, such as one from a
newer version, is kept there too before a save in the app or the browser
replaces or clears it. If it is the file with the photo's other cards that
cannot be read, the app refuses the save and changes nothing.

An AI-generated variant carries its look in pixels and has no editable XMP
develop. Reverse-fit estimates an engine recipe from that look; copy the
fitted develop to Original when you want an editable recipe, and a `.xmp` you
can export, for the full-resolution source. **＋ Save as version** snapshots an ✎ card's develop; a pristine ✨ card
has nothing to snapshot.

A **◭ Reverse-fit** card develops the negative the fit started from. The look
the fit worked out is the card's base layer, masks and colour field included,
and an empty manual layer over it is ready for your own adjustments
([Manual layer and base layer](#manual-layer-and-base-layer)). The
Reverse-fit fold names both ends: **From** is a menu of the ▣ Original card and
every **◈ Denoised negative** / **▦ Stacked** card, and **To** is a menu of
every card in the strip — the fit solves for that card as it would export.
**Automatic** under **To** is the card you stand on; a reference file you pick
takes the menu's place. The fit is not offered when **From** and **To** are
the same card. **Automatic** under **From**
is the ◈ / ▦ card you stand on, else the first one in the strip, else the ▣
card — its own in-place master after a heal or clone on it, else the loaded
file. The fit is solved on that negative, the ◭ card renders and exports from
it, and the fit's save links it in `pixels.json` so a reopen restores the same
pixels.

A **◈ Denoised negative** card is the negative AI-denoised into its own
16-bit master. Develop it like the ▣ card — heal and clone stay in place on
it, a `.xmp` from it carries the sliders only (run Lightroom's own Denoise
there), and the export-time AI denoise sits out on it because its master is
already denoised — in the browser's export and download and in `auto
--denoise` too, once the card is saved as the active one.

**Spot removal you did in Lightroom comes across.** If a photo's `.xmp`
carries Lightroom's healing — dust, a power line, somebody in the background —
then once you have read it in, the Retouch panel shows an **Imported removal**
line whose **ⓘ** says how many areas it found, and the canvas has them off. Those repairs are AutoShade's
own: for all but the plainest kind Lightroom keeps its result in Adobe's store
rather than in the sidecar, so the panel also says how many areas Adobe
synthesised and leaves a **✨ Regenerate those areas** button, which paints
exactly those shapes into Generative Fill's painted area and re-runs the generative
model over them (an empty prompt removes; the result lands as a fill layer on the
card, like any other fill). One thing to know when you export: a merge into an existing
`.xmp` keeps your original removal block untouched, but a sidecar written where
none existed carries no removals at all, and **Export .xmp beside the photo**
names that.

Each of Generative Fill, Heal and Clone Stamp carries its own **🖌 Paint area**
button (with a **🗑** beside it once something is painted) and its own painted area — what you paint for one tool is
not what another reads — and the **Brush size** slider appears under whichever
brush is armed. Every brush shows as a ring of its own size in place of the
pointer, inks the moment the button goes down, and flashes its size for a
second when `[` / `]` (each press about 15 %) or the slider changes it; the
radius runs from 4 to 200 screen pixels. **Feather** and **Flow** under Brush
size are shared by every brush: Feather softens the outer part of the disc (an
inner ring on the canvas marks where the fade starts), Flow is how much one pass
lays down so a low flow builds up as you go over the same place; their defaults,
0 and 100, are the hard full-strength brush of earlier versions. A generative fill does not touch the card's pixels. The model is shown the picture
of the card's base layer — sliders and masks applied, in the uncropped
frame the brush paints in, without the manual layer and without the lens blur,
which are both drawn over the result — the painted area is regenerated (an empty prompt
removes it), and the result lands as a **fill layer** over the base layer's develop: the
card's pixels, its crop and its ▣ negative stay as they were, and the fold lists the
card's fill layers under its button, each with 👁 to hide it, ✕ to remove it and an
opacity slider. A card that had one develop gets an empty
[manual layer](#manual-layer-and-base-layer) over it in the same step, so what
you adjust there next changes the filled area too. Fill layers are saved with the card (Ctrl+S) and drawn on every
export; Ctrl+Z takes the last one off. The model redraws the whole frame a
little brighter or darker than it was sent, so before the regenerated area is
pasted it is levelled by how far the model moved the parts it was meant to
leave alone, and its edge meets the colours around it. With nothing painted,
the same fold edits from words alone: write what to change ("remove the wires
on the left", "make the sky bluer") and press **✨ AI edit** — the model is
sent the same picture with no mask, and only the area its answer changed
lands as the fill layer (the status line says what share of the picture that is).
A fill layer matches the base layer as it was when the fill was made: after a large
change to the base layer, fill again. Changes on the manual layer need no new
fill. Lightroom has no place for a
fill layer: the `.xmp` carries the base layer's adjustments, and **Export .xmp beside the
photo** names what stayed behind — the fill layers, and the manual layer once
it changes the picture. Pasting a develop onto another photo
leaves the fill layers out (they are this photo's pixels), and turning the photo is
off while a card holds one. Through v1.6.7 a fill landed as a new **✨ AI generated** card
instead. The browser's Fill and the CLI's `retouch` still composite onto the
source's own develop — since v1.17.0 its base develop, the camera profile and
Look the photo starts from.

**Adjust generated image** is GUI-only: the browser and CLI retain region
retouch and have no whole-image adjust entry.

**Render device** in the Reverse-fit fold chooses what draws the fit's small
previews: **CPU**, the default, or **GPU**, which hands them to the graphics
card and can be faster. The result is the same either way. Where the card
is missing or a develop uses something it cannot draw, the processor draws
instead. The choice is remembered. It covers the fold's own fit; a Workshop
step and `match` use the processor unless `AUTOSHADE_FIT_GPU=1` is set (Windows
and macOS; the Linux command line has no graphics-card fit).

Reverse-fit uses its own **Reverse-fit strength** control in the Reverse-fit
fold. It has five steps; each keeps everything the step before turns on, and
the line under it says what the selected step does:

| Step | Strength | Local areas | Semantic regions | AI review |
|---|---|---|---|---|
| 1 · Light | 65% | off | — | off |
| 2 · Standard (default) | 65% | on | 2 | off |
| 3 · Strong | 85% | on | 2 | off |
| 4 · Full | 100% | on | up to 4 | off |
| 5 · Full + AI review | 100% | on | up to 4 | on, may retry once (paid API: up to two vision calls) |

On the command line `match --level 1..5` (or `light`, `standard`, `strong`,
`full`, `reviewed`) picks the same rows; the separate `--strength 0..1`,
`--zoned`, `--regions`, `--ai-judge` and `--deep` flags remain for any other
combination. A settings file from before the stepped control opens on the step
its old switches stand for: the AI review on gives 5; otherwise four regions
give 4, local areas off give 1, and a strength of 92.5% or more gives 4, of
75% or more 3, and anything lower 2.

The strength is the fit's honesty budget; the Analysis fold's
Strength above it does not reach the fit. At or below the shipped 65% setting the historical path is
byte-identical, including white balance: a demand outside its budget remains
as-shot. Above 65%, WB demands outside the widened budget shrink along the
requested Kelvin/tint direction and are disclosed. Like every control, the white
balance must also leave no brightness-and-hue band of the photo farther from
the target than it found it; where it would, it is scaled back toward as-shot
(to as-shot if nothing less is admitted) and the report says by how much.

Since v1.3.0, the full solve has a white balance too, not only the Atmosphere
path. It is solved from the same population estimator — since v1.17.0 only the
colour change EVERY brightness range of the photo shares (the shadows', the
midtones' and the highlights' own medians of their pixels' colour change,
with the brightness change taken out; the smallest of them when they all ask
the same way, nothing when two disagree, because one light moves every
brightness the same way). What a range asks beyond that goes to the Color
Grading wheels (shadows, midtones, highlights), each solved from its own
range's pixels and shipped only as far as the frame vouches for it and, since
v1.17.1, as far as the reverse-fit strength allows — each wheel's Saturation
at most 6 at Strength 0, 18 at the default and 45 at 1, the mixer's own band
ceiling on the wheel's scale, with a report line when a wheel is held there —
so a
photo graded warm in the shadows and cool in the sky keeps its white balance
as shot and takes the split tone on the wheels. The white balance is read from the frame as the tone stage left it
rather than from the untouched source, so a strong contrast move is no longer
booked as a colour cast, a warm move no longer comes back green, and a bright
sky that asks to stay cool is no longer yellowed by a warm majority below it —
and then RENDERED and
checked against the target's own 12×8 cell means before it ships: if the
render did not move the frame toward the target, the recipe returns to as-shot
and says so. A same-frame pair whose light did not change therefore still
reports `temperature_k` unset. Since 2026-10-21 a white balance the cells
refuse only on its SIZE — most cells asked for the move's direction, and a
tenth or more of the frame was pushed past its own target — is not returned
to as-shot: the largest share of the solved move whose render the same cells
do vouch ships instead, provided the cells that refused the full move mostly
stop refusing at that share (otherwise they were not asking for less of the
move but for none of it), and the sentence prints that share beside the
refused full move's verdict. A frame whose cells want opposite moves stays
refused.

The tone stage reads every paired pixel since 2026-10-21, not only the
near-grey ones: on a street whose grey pixels are the shadow walls the target
crushes, the grey-only map asked for contrast 100 and took the whole frame's
shadows with it. The tone stage and the residual tone curve each answer for themselves too,
on the tonal reading (the lightness-distribution term of the look error, the
one thing a tone move controls): rendered, the tone sliders ship only if they
bring the frame's tones closer to the target's than the untouched source's by
more than the fit's own rounding — otherwise they ship nothing and the later
stages solve from the untoned frame — and the curve on top of the sliders
ships only if it brings them closer still by the same margin. Each
refusal has its own sentence. Before this the
only such check was the one at the very end, which returned the WHOLE recipe
to neutral — on a lantern-lit street the white balance the cells had vouched
was thrown out with the tone move that had harmed the frame.

**How the fit decides a result is closer** (v1.18.0). The fit measures the
distance to the target as a colour difference: pixel by pixel, on lightly
smoothed neighbourhoods so that grain and sharpening do not count, wherever
the two pictures show the same thing; as the difference between their
lightness and colour distributions wherever they do not (a repainted sky, an
invented texture) — in the same units, so one step of colour costs the same
either way. Every stage and every control has to bring the picture closer by
more than the fit's own rounding (the smallest difference it makes by
rounding its own sliders); a smaller gain counts as no difference, and no
difference goes to the simpler recipe, so a control that earned nothing is
set back to zero and the report names it. A local correction — a zone, a
band, a tile, a mask — is judged on its own pixels, and the rest of the
picture only checks that it did not get worse by more than that rounding.
Before the recipe ships it is
rendered once more at full size, the way the export renders it, and the
report prints that reading beside the preview's and the untouched starting
point's; the fit starts from the picture the export would make of the
untouched recipe, so an untouched recipe reads as identical to its own
export.

**When a region was repainted rather than re-graded.** An AI variant that
recolours the sky and leaves its layout alone breaks the pixel-to-pixel
correspondence inside that region, and reverse-fit used to withhold the zone's
colour and tone controls on exactly that ground — correctly for the pixels,
wrongly for the region. The same 12×8 cell check now answers for a REGION too —
but only where that region's own structural reading says its pixels are not each
other's counterparts, because a region whose pixels do correspond may not
overrule them. Where it applies, the withheld move is rendered and put to the
target's own cell means over that zone, and it ships only if most of the
region's cells moved closer to their own targets *and* in the direction those
targets ask for. Per control class you will see one of: nothing at all (the
evidence was never in question); *withheld … zero-evidence hue bands*, the
sentence unchanged from before, for a region whose pixels do still correspond
and were therefore the ones asked; *shipped on REGION evidence* with the three
shares it was admitted on; *shipped at … of the solved move on REGION
evidence*, when the cells agreed on the direction of the move and refused only
its size — the largest share of the move they do vouch is what ships, and the
sentence prints the refused full move's verdict beside the shipped share's
three shares; or, for a region past the pairing line whose cells
said no, that same refusal with the shares it was decided on — including the
case where the cells *abstained* because nothing in that region carried
measurable evidence. Where the cells were asked, a refusal is a measurement now
rather than a silence. A zone whose own structural reading
is past the pairing line also says which estimator solved its tone, because a
per-pixel regression reads a repainted texture's contrast low.

**A step the target has is not a seam.** Since R37 the boundary gate that
holds every zone, band and tile reads the target too: where the target's own
boundary steps — a sharp horizon under a hazy source — the correction may
reproduce that step, and only what it introduces beyond it is charged against
the seam ceiling. The target's step is read as an average over each evidence
cell, so a repainted texture's pixel noise neither grants nor refuses
anything. The pass line says how much the target asked for (`of which the
target's own boundary asks …`).

**A correction that shrank is judged again.** The boundary gate negotiates an
over-budget correction down to a strength `k` rather than refusing it, and since
R39 (v1.6.0) the correction that ships at that strength is held to one more
test: it must leave its own zone no worse than the same render without it, and
the frame within the drift its attachment was allowed. A correction admitted at
full strength can fail this once shrunk and is then refused with its readings
(`refused after its boundary shrink to k=…`); the survivors are gated again
from full strength.

**A tile edge cannot hide a step behind a smooth sky.** The reference pair's
sky tile that shipped at k = 0.134 — a pale block no gate had judged — passes
the test above (what its acceptance read improves), and what let it through
was the boundary ruler itself: it budgeted each crossing by the scene's own
change over three pixels, so a smooth gradient bought a tile edge a step of
its own size. Since R40 (v1.6.0) a hard-edged mask's crossings are read as
discontinuities — the step less the sky's own trend on either side — and
budgeted only by a discontinuity the scene already has there, so in smooth
sky the budget is one code value at the crossing and the tile is shrunk to
fit it or refused. On the reference pair the re-fit under this ruler no
longer attaches that tile at 0.85; at 1.0 it attaches at k = 0.119 (0.161
before), and what remains of its edge is a soft ramp of about two code
values across ten pixels of a 1000 px render, not a step.

**A sky can earn bands.** When the sky or land residual has a measured vertical
colour pattern, the fit trials two or three overlapping corrections in place
of the single zone. Each band must pass the same evidence and quality gates,
and the set must improve the zone without worsening the boundary readings
at any band break or at the horizon. Those readings compare the render with
the target as cell averages (since R37; ranking single pixels against a
repainted texture had refused every band on the reference pair): no cell may
move away from the target by more than a seam's worth, and the average may
not move by more than a code. The fit also checks the target's actual step
within each boundary cell; shrinking a replacement preserves the original
correction's tone while reducing the new band differences.
The mask list names each `sky · band 2/3` with its Intersect components visible.
An unstructured residual keeps the single correction and says why. Hard spatial
tiles now use four intersecting gradients; a guided edge retains its bitmap
only when the native trial fails the shared gates or fits the photo worse
than the bitmap on the tile's own cell or on the whole frame — the tile's
note prints both residuals. The native trial's gate reads the tile's edge
where the preview paints it under the photo's lens profile (R38): before, a
contour taken at the tile's stored coordinates sat a few pixels off that
edge, the seam ruler measured nothing there, and a gradient tile could ship
as a visible rectangle in the sky. The save
line therefore counts only the Bitmap corrections/components that remain.
Lightroom 9.4 reads the native composition and keeps it through its own
rewrite of the sidecar (measured 2026-09-12 on the reference pair's sidecars:
every correction, gradient and Select Sky component came back; only
AutoShade's intent attributes did not, and since v1.3.1 the zone roles ride
in the payload and in the corrections' names instead). AI alpha keeps its
separate disclosure. A mask's recolour (the fit's per-channel gains) has no
Lightroom slider; since v1.17.0 the sidecar writes it as that mask's
Temperature and Tint, the pair whose rendered effect comes nearest on a
range of greys, with the Exposure nudged back by whatever brightness that
move adds. Only a recolour stronger than Temperature and Tint can reach is
still named, by **Export .xmp beside the photo**.

**The colour field.** From the 65% default up (never below it), the fit may
also attach a smooth 12×8×8 local colour/tone field — the residual its masks
and range bands cannot shape; at the default it is held to a per-channel gain
of 0.35, at 85% 0.61, at 100% 0.80, so the default's field is the most
conservative of the three. It appears in the develop panel's **Local Masks**
section as its own row, `▦ Colour field · engine-only` (on the base layer,
when the card has two), with an eye to mute it
and an Amount slider; deleting the row removes it. It is the first control in
this app with **no Lightroom equivalent at all**: classic XMP has no
coordinate system for a smooth local field, so the **Export .xmp beside the
photo** note names it among the things Lightroom cannot render, and the `.xmp`
itself says so in an `asr:NotCarried` line (v1.17.0). Your rendered exports are the faithful delivery of a photo with a
field. Since v1.3.1 the `.xmp` you export still carries the field inside
AutoShade's own payload, and reading that file in again restores it. Copy/paste to another photo drops it and tells
you — its cells are measured on this frame's own geometry and mean nothing on
someone else's picture. At or below 65% no field is attached and the recipe
file does not carry the key at all.

Where a region was repainted, the field is solved twice and the target decides
which answer each of its 96 cells keeps: the ordinary structure-weighted solve,
or a support-free one with a wider per-channel gain that the Reverse-fit
strength sets. A cell takes the second only if rendering it moved that cell toward its
own target; the rationale line says how many of the measured cells did. A cell
the pixel evidence could not read at all — a featureless sky the target
re-synthesised smooth reads as "texture gone" to the structural instrument — is
read on the region pairing instead when it lies inside a region the segmenter
found in both frames, and takes the second solve on the same cell-mean verdict
as the measured cells; a second rationale line counts those. So is a cell the
pixel evidence reads on only a minority of its pixels: a few surviving patches
of texture do not answer for the area around them.
The field is then dropped whole if it makes the frame worse, or if it improved
the frame by making the sky or the land zone worse.

With local areas on (steps 2 to 5, or `match --zoned`), reverse-fit always solves the global recipe
first. Successful segmentation adds up to four disjoint semantic class bitmap
corrections; each region selects Full or Atmosphere independently. If
segmentation is disabled or unavailable, the same entry automatically tries
evidence-gated native luminance ranges and then colour ranges instead, and if
no band is accepted the global recipe is kept. A range band is retained only when its composed
evidence-weighted frame is no worse than the running global/banded result.
The historical two-region route is the default. Steps 4 and 5 in the GUI, or
`--regions 4` on the CLI, opt in to the expanded route. It performs one OneFormer inference per frame and may take
longer. The default two-region path keeps its single corrections unless
residual-earned bands pass every gate. A zone whose dials did not move gets
one typed `ZONE_ALREADY_MATCHED` note.
Generated range masks persist as editable **Luminance range** cards with their
four ordered bounds and **Colour range** cards keyed to one hue band's mean
colour; their sentinel-hosted range components project to Lightroom XMP as the
masks Lightroom itself writes. The sky and land zones project too, as
Lightroom's own **Select Sky** mask — the land zone is that same component
inverted — so Lightroom rebuilds its own sky alpha from them, while the raster
AutoShade renders from is its own (**Export .xmp beside the photo** says 「AI
masks ×N re-derived locally — not Adobe's raster」). **Invert** now reaches the sidecar on a brush
or AI mask as well as on a gradient, and a Lightroom mask that arrives inverted
renders inverted here: both used to drop the flag silently, so an imported
inverted sky selection painted the sky it was meant to exclude. The opt-in
four-class region bitmaps, retained refined tiles and free-form field masks
remain engine-only with the named bitmap loss. Native gradient tiles and
semantic bands carry their complete geometry composition.
The luminance family runs first and the colour family on the frame it leaves,
each gated as a stage of its own.

The mechanics — population-scoped verdicts, the local-field ceiling, quadtree
tiles, and guided refinement — are in [What is new here](../README.md#what-is-new-here)
§5–§8. What you see in use: both analysis rasters share one geometry (the
target is resampled into the source's analysis thumbnail), so a one-row
rounding difference can no longer switch the structural evidence gate off; the
global recipe and frame-wide range bands are judged on the whole frame, a
semantic zone or spatial tile on its own members. The analyzer produces
numbers only and never enters the recipe, the engine, or the sidecar; after
every producer the rationale states its ceiling, whether the remainder is
band-shaped, tile-shaped, linear or free-form, which stage it skipped when a
producer already reached the ceiling, why a field-proposed band was absorbed
or refused, and which luminance bins vary too much in space for a value band
to describe them (bins 3 and 4 on the calibration pair, at 29.1/255 and
28.7/255 against a 15/255 line). Shape is read only on the pixels the field
actually measured, so an unmeasured region cannot pose as structure; a
remainder the 4x4 tile means do not explain halves the quadtree's budget from
four tiles to two, and the quadtree stops at a 4x4 grid and that cap.
Range masks are never spatially refined, neither luminance nor colour: the
guided filter refines silhouettes and tile collars, and an observed domain is
not something it has evidence about.

The free-form field-mask pass then consumes only the remainder not already
covered by accepted tiles. It uses the field's frozen per-pixel weight, keeps
opposite signs in separate 4-connected components, and discloses every
proposal and typed refusal before or after fitting; the layer is enabled with
the field by default and is disabled whenever the field layer is disabled; there
is no separate user-facing switch.

## 5. Export

Open Export with the toolbar, `Ctrl+Shift+E`, or `Ctrl+E`. Choose JPEG, 8- or
16-bit PNG, or 8- or 16-bit TIFF; set JPEG quality, long-edge size, output
sharpening, and sRGB, Display P3, or Adobe RGB delivery color space. Resizing is
the last step, uses Lanczos3, preserves aspect ratio, and never enlarges a
smaller image.

An export never replaces a file exported earlier: when the destination folder
already holds that name, the new file gets a number (`name.developed-2.tif`),
and the status line says which file was written. A path you pick in the save
window is yours to replace.

A header's ● describes this photo. Saved preferences — Export's delivery
settings and the AI Style, Strength, and Reverse-fit strength dials — never
light it. The AI header lights only for a verdict on screen or a typed Direction.
The Export header carries no ●; hover over the toolbar's Export button to read
the current delivery summary.

An analysis's verdict, rationale and deep-thinking working sit in one box at
the top of the Analysis fold, as tall as the text needs up to about eight
lines; a longer analysis scrolls inside it and adds **View full text…**, which
opens the whole text in a window you can move, resize and copy from. The box
keeps its height when you drag the panel wider — the text re-wraps inside it
and nothing below it moves.

**🤖 AI Denoise on export** runs the AI denoise inside every full-resolution
delivery — a RAW on its sensor mosaic, a baked source through SCUNet — at the
Export fold's own **Export denoise strength** dial: the same law as the Detail
fold's dial and the same 71% RAW / 50% baked start, but its own setting: moving one never
moves the other. The batch render skips it, and so does a ◈ Denoised card,
whose master is already denoised. The export summary echoes the amount ("AI
Denoise 71%") and carries none on a ◈ card.

CLI exports use q95 sRGB. `--long-edge N` is available on `apply`, `auto`, and
`batch --render`; `0` or omission means full resolution. It is deliberately an
export option rather than a recipe field, so one recipe can deliver both a
master and a web copy.

## CLI reference

The following commands and flags match the command definitions in
`src/main.rs` (a test checks them flag for flag against each command's
`--help`):

```text
autoshade decode <src> [-o|--out FILE]
autoshade analyze <src> [-o|--out FILE] [--guidance TEXT] [--guide library|direction] [--style 0..1] [--strength 0..1] [--adherence 0..1] [--embed|--no-embed] [--deep] [--reference-image]
autoshade apply <src> <recipe.json> (-o|--out) FILE [--long-edge N]
autoshade auto <src> [-o|--out FILE] [--guidance TEXT] [--guide library|direction] [--style 0..1] [--strength 0..1] [--adherence 0..1] [--embed|--no-embed] [--deep] [--reference-image] [--denoise] [--denoise-strength 0..1] [--denoise-model NAME] [--long-edge N]
autoshade denoise <src> [-o|--out FILE] [--strength 0..1] [--model NAME]
autoshade batch <dir> [--render] [--limit N] [--include-baked] [--jobs N] [--long-edge N]
autoshade eval <dir> [--xmp-dir DIR] [--limit N] [--jobs N] [--fresh] [--state FILE]
autoshade export-xmp <raw> [-o|--out FILE] [--beside] [--force]
autoshade library-build <dir> [--describe] [--raw-root DIR]
autoshade library-search <photo> [--style 0..1]
autoshade reimagine <src> --prompt TEXT [--fidelity high|low] [--quality low|medium|high|auto] [--fidelity-retry] [-o|--out FILE]
autoshade match <src> <target> [--render] [--zoned] [--regions 2..4] [--strength 0..1] [--level 1-5|light|standard|strong|full|reviewed] [--plug-ins] [--style-prompt] [--ai-judge] [--deep] [--negative RAW] [-o|--out FILE]
autoshade correspond <source> <target> [-o|--out FILE]
autoshade retouch <src> --mask FILE [--prompt TEXT] [--quality low|medium|high|auto] [--full-res] [-o|--out FILE]
autoshade heal <src> [--mask FILE] [--no-auto] [--full-res] [-o|--out FILE]
autoshade stack <frame1> <frame2> [frame3 ...] [--kind hdr|fuse|focus|noise] [--no-align] [--long-edge N] [-o|--out FILE]
autoshade workshop <photo> --say TEXT [--say TEXT ...] [--bench FILE ...] [--box L,T,R,B] [--yes] [--folder DIR] [--modules] [--plug-ins]
autoshade pair measure <A> <B> [--a-master FILE] [--area all|sky|ground|subject|box ...] [--box L,T,R,B] [--json]
autoshade pair composite <A> <B> [--a-master FILE] [--fill FILE ...] [--area all|sky|ground|subject|box] [--no-light] [--no-grain] [--no-dehaze] [--box L,T,R,B] [--json]
autoshade module list
autoshade module check <file>
autoshade module run <name> <photo> [--set NAME=VALUE ...] [--area all|sky|ground|subject|box] [--box L,T,R,B] [--a-master FILE] [--json]
autoshade serve <dir> [-p|--port N]
autoshade recipe-schema
```

`<src>` is a RAW or baked image. No command writes a `.xmp` except
`export-xmp`: `analyze`, `auto`, `match` and `batch` keep the develop in the
store. `export-xmp` writes a RAW's SAVED develop as a Lightroom / Camera Raw
`.xmp` — to `./out/<name>.xmp` by default, to the path `-o` names, or with
`--beside` into the RAW's own folder, where Lightroom reads it (a `.xmp`
already there is replaced only with `--force`, and is merged, not discarded:
what AutoShade does not model in it is kept). It refuses a photo with no
saved develop or a neutral one, a photo that is not a camera RAW, and a
develop that sits on AI-generated pixels. `match` and `analyze` write a develop
with one layer; `apply` draws one that has
[two](#manual-layer-and-base-layer) as the desktop app does. `apply` also takes a Lightroom `.xmp`
sidecar in place of the recipe, and since v1.16.0 it stamps the camera's lens
profile from the sidecar's own lens switch exactly as the desktop app does when
it reads that sidecar in (a sidecar AutoShade wrote, with its
lens keys unedited, gives back the develop's own lens profile, v1.17.1), so
one sidecar renders one geometry on
both surfaces. Since v1.17.0 a sidecar starts from the photo's camera base
look like any other develop, and a camera profile and creative profile it names
add only their colour tables, read from your Camera Raw install.
`auto` is `analyze` plus render.
`batch` analyzes RAWs by default, skips baked photos unless `--include-baked`
is set (avoiding duplicate analysis and billing for RAW+JPEG pairs), and
defaults to three photos in flight; `--long-edge` on `batch` requires
`--render`. `eval` defaults to serial work and resumes from its state file.
Denoise-strength/model overrides require `--denoise` on `auto`. A denoise
strength defaults to 0.71 on a RAW and 0.5 on a baked source, on every surface
(`denoise` and `auto --denoise`, the web export, both GUI dials). On a RAW the
network cleans the sensor mosaic at honest sigma; the dial returns only
linear-light luminance residual after demosaic and calibration; `denoise`
then writes a neutral 16-bit develop of it, and `--model` (a SCUNet tier) does not apply. On a baked source
SCUNet runs on the pixels: the value blends the luminance, colour noise is
removed in full from 0.5 up, and 1.0 is the model's whole output. `retouch`
without `--prompt` removes what the mask covers — the area is continued from
its surroundings and nothing new is put there; the GUI's and the browser's
Generative Fill treat an empty prompt the same way.
`stack` takes two or more frames of one scene, the FIRST being the reference
whose framing and exposure the result keeps, and writes a 16-bit master; it
prints each frame's measured exposure and alignment travel, and `--no-align`
skips the alignment for frames shot on a tripod. After an HDR merge it also
writes a recipe named after the master (`<master name>.recipe.json`) into the
Delivery folder (`./out` unless you moved it), even when `-o` puts the master
elsewhere, with the SDR rendition switched on and the recovered stops filled
in, because that is the only way to reach them.
`workshop` holds the Workshop's conversation without a window: each `--say`
is one message, the photo is A and each `--bench` photo B, C, … in order, and
`--box` is the area a heal or a fill works on, as fractions of the frame. It
prints what the workshop said, the steps it chose and how each ended, and the
requests the conversation sent. The steps that would wait for a confirmation in
the window are listed and not run unless `--yes` is given. New masters and
exports go to the Delivery folder; the develop is written to the store only by
a `save` step — and by an `each`, which saves each photo it runs on.
`--folder` names the folder an `each` over the folder works through (its
photos other than the photograph); without it such an `each` is refused.
`--modules` switches the custom modules on for the session; `--plug-ins` is
`match`'s, for its `fit` step. `module` works on them without any model call:
`module list` lists them, the built-in modules first, marked, with the command
that runs each (the two-photo composite is `pair composite`; `module run` on a
built-in name says so), `module check <file>` checks a formula (a text file)
or a module file and prints each name's type and how many image planes it
holds at once, or why it is refused, and `module run <name> <photo>` runs a
saved one — `--set name=value` for its sliders (the others take their
defaults), `--area` and `--box` as for `pair composite`, `--a-master` for
pixels from a card's master — into a new 16-bit master in the Delivery
folder, printing what it changed (`--json` for the numbers). The file and
the language they check are in [Workshop modules](MODULES.md).
`pair` runs the Workshop's two-photo steps on their own, through the same
functions the window uses ([Two photos in the Workshop](#two-photos-in-the-workshop)).
A is the photo the other one is put on, and every output is in A's frame and
at A's size; B is the other photo. Both are read as they open, with no
develop of their own. `--a-master` takes A's pixels from another file made
from photo A (a card's master, such as a denoise's 16-bit TIFF) while A stays
the photo whose metadata gives the lens and the full size. `measure` lays B on
A, prints the alignment per area, the exposure difference, the
disagreements and the program's own sentences, and writes the map of the
disagreement as `<A>.pair-map.jpg`; `--area` repeats for more areas (the
whole frame when none is given). `composite` puts B's `--area` (the whole
frame by default) into A with the light, grain and haze matched —
`--no-light`, `--no-grain` and `--no-dehaze` leave a stage out — and writes a
16-bit TIFF master `<A>.composite.tif` and the map; each `--fill` is another
photo of B's moment for where B does not reach, in order (named C, D, … in the
sentences). It also prints the memory it budgeted and the free memory then.
`--box` is the box area as left, top, right, bottom fractions of A as it
opens (before any crop or turn). Both commands write into the Delivery folder
under a fresh numbered name, never over a file, print every path they wrote,
and with `--json` print one JSON document with the full reports instead.
A 16-bit TIFF or PNG master from `stack`, `heal` or `denoise` carries the sRGB
profile an sRGB export carries (v1.6.3): another editor reads its colours as
they are, and reading it back raises no untagged-16-bit warning.

**`match` on a denoised or stacked master (v1.6.2).** `match` fits what the
desktop app fits. A RAW is fitted
on the base develop of its sensor frame — the camera profile and Look the
photo starts from (v1.17.0) — with the photo's calibration (that start, lens
profile, as-shot white balance) composed into the solve. The target's own geometry is read before any pixel is compared
(v1.16.0): a target you exported from Lightroom with the lens profile on is
paired as it stands, with the photo moved into that corrected frame
(v1.17.0), one exported without it is paired as it
stands and the recipe's distortion and chromatic-aberration corrections are
switched off so the render keeps the geometry the target has, and when neither
reading wins clearly the fit says so, leaves the lens profile as it was and
compares the target with the photo as that profile renders it (v1.18.0), so
what it judges is the frame you will export. A master `denoise`
or `stack` wrote is a baked image that carries no
calibration of its own, so name the RAW it was made from (for a stack, the
first frame) with `--negative`: the calibration then composes on top of the
master's pixels, exactly as the desktop app fits a ◈ Denoised or ▦ Stacked
card, the fit reads the same structure the RAW's fit reads, and `--render`
shares the RAW's frame. Without the flag a baked source is fitted under the
calibration its own saved develop carries, composed the same way — the
desktop app's rule for a baked file. For a file nothing has calibrated that
is none, and it is fitted as it stands: on the reference pair a bare
denoised master read its sky at a structural divergence of 0.716 against
the RAW's 0.649 — across the 0.65 line into the bounded atmosphere solver —
and rendered without the lens profile. A master fitted once with
`--negative` keeps its RAW's calibration in its saved develop, so a later
`match` on it without the flag fits under that calibration too. A RAW
source refuses the flag: it is its own
negative, and `match` on it describes the RAW itself, which is what its
saved develop, and a `.xmp` exported from it, render afterwards.

### The reference library — `library-build` and `library-search`

`library-build <dir>` measures every finished photo under `<dir>` (searched
recursively) with the local SigLIP 2 model and writes `reference-library.json`
in your develop store; a rebuild measures only new or changed photos. It ends
with one line: `reference library -> <file> (N finished photos, P with look
phrases, S with settings)`. `--describe` and `--raw-root` are described under
[Configure and use the AI features](#configure-and-use-the-ai-features).
`library-search <photo>` is the offline diagnostic: it prints which references
a library-guided develop of that photo would get, in the search's own numbers,
and never calls a paid model. It shows the photo's light (daylight, golden
hour, dusk, night, overcast), then the finished photos closest in scene with their
scene and light scores and whether each clears its floor — a reference must
clear both, so a photo may get fewer than three references, or none. Your own
finished version of the same frame is the one exception to the light floor
(shown as `same frame: light floor waived`).

### Where your `.xmp` sidecars are — `--xmp-dir`

`eval` pairs each RAW with the `.xmp` sidecar your editor
wrote. By default that is the file **beside the RAW**, which is where Lightroom
and ACR put it. If yours live somewhere else — an exported catalogue, or a
photo volume you cannot write to — point `--xmp-dir` at that folder and three
places are searched, in order:

1. `<xmp-dir>/<the RAW's folder relative to `<dir>`>/<name>.xmp` — a sidecar
   tree that **mirrors** your library;
2. `<xmp-dir>/<name>.xmp` — one **flat** folder of sidecars for a nested
   library;
3. `<the RAW's own folder>/<name>.xmp` — beside the RAW, as before.

The extension matches in any case (`.xmp` or `.XMP`) on every platform,
Windows and macOS alike. The stem does not: a sidecar belongs to the photograph
whose name it carries exactly.

On `analyze` and `auto`, `--embed` lets the local SigLIP 2 sidecar measure the
photo so the reference library can be searched, and `--no-embed` refuses it
(the develop then goes without references); either flag wins over the
environment, and neither writes to it.

`--adherence 0..1` picks the prompt tier the proposer and verifier are told:
`<=0.40` Hint, `0.40..0.70` Direct, above `0.70` Brief, default `0.65`
(Direct). It never moves a render bound. It does nothing without a direction
that guides the develop, which is why the desktop app greys the slider out
until the switch is on **Direction** and Direction has text.

Every setting below is named `AUTOSHADE_*`. Up to v1.1.0 the app was called
Autoshop and these variables were named `AUTOSHOP_*`; the old spelling still
works everywhere, warns once naming its replacement, and is removed in the
release after this one. Where both are set, the `AUTOSHADE_*` one wins.

Three environment overrides steer the reference library, each read in exactly one place:

| Variable | Effect |
|---|---|
| `AUTOSHADE_STYLE_EMBED` | `1`/`0` — use the SigLIP sidecar. Set (any value) beats the GUI preference; `--embed`/`--no-embed` beats both. |
| `AUTOSHADE_STYLE_DESCRIBE` | `1`/`0` — write look phrases with the local model during `library-build`. Set (any value) beats the GUI preference; `--describe` beats both. |
| `AUTOSHADE_SEND_REFERENCE_IMAGE` | `1`/`0` — also send the reference photos themselves (not just their phrases) with `analyze`/`auto` proposals; `--reference-image` turns it on per run. Destination-trust: only your own environment or user-level settings can set it — a downloaded photo pack's `.env` cannot, because it decides whether your photograph goes on the wire. `batch` never sends one. |

`match` itself is local inverse rendering and needs no AI. It starts from the
[plug-ins](#plug-ins) of the photo's saved develop and names the ones on in the
result; `--plug-ins` lets it switch others on, as the window's checkbox does.
Its optional `--style-prompt`, `--ai-judge` and `--deep` paths use the analysis
model (and so does `--level reviewed`); `--deep` permits one guided retry.
`heal` can use a supplied mask offline, while its automatic detector uses the
analysis model.

## Lightroom and XMP interoperability

A `.xmp` is read only when you ask — the question on opening a photo, **Import
adjustments from an .xmp…**, or `apply` on the command line — and written only
when you ask: **Export .xmp beside the photo**, the web UI's **Export .xmp**
download, or `export-xmp`. Nothing below happens on its own.

AutoShade reads and writes sidecar XMP for global settings, point curves, the
parametric curve, HSL, the B&W mixer, Point Color, camera calibration,
crop, and supported local corrections; the writer merges owned fields into the
existing document and preserves unmodeled content byte-for-byte instead of
round-tripping the whole file through a general XML serializer. Linear and
radial masks round-trip as editable geometry. A mask's Color swatch
(`crs:LocalToningHue` / `LocalToningSaturation`) is read, rendered and written
back since v1.17.0; before that it was imported as a setting the engine could
not draw and written out as 0. Lightroom brush dab streams are
imported from the sibling `MaskBrushTable`, validated and Brotli decoded, then
rendered with AutoShade's measured brush model. Classic XMP does not contain
Lightroom's computed subject/sky/object alpha or arbitrary bitmap alpha, so
AutoShade preserves the selection intent and clearly re-derives the mask with
its own local model; generated image variants remain generated pixels until
reverse-fit produces an editable recipe.

Lightroom draws a mask's edge by its own rules: along a strongly adjusted
silhouette its rendering of a sidecar and AutoShade's can differ over the few
pixels of the mask's soft edge (see *Add local masks*).

**The sidecar carries the whole develop (v1.3.1).** Everything above is
what the Camera Raw settings can say. A sidecar AutoShade writes also carries
the develop itself — the recipe exactly as the app holds it, plus the mask
rasters nothing can re-derive (the fit's bitmap tiles and zone alphas) — as
properties in AutoShade's own XMP namespace on the same document. Lightroom
9.4 preserves those byte for byte when it rewrites the file (measured
2026-09-12: a 15 KB recipe and 250 KB of rasters came back unchanged, moved
into XMP's compact attribute form), while it drops unknown `crs:` items and
AutoShade's per-mask intent attributes. When such a sidecar is read in again,
AutoShade reads the Camera Raw settings as before and then reconciles them
with the payload: where Lightroom changed a value, Lightroom's value wins —
measured, since v1.17.1, against a record of the document as AutoShade wrote
it, so the camera profile, Look and lens switch an existing Lightroom sidecar
brought into the export are not mistaken for edits;
everywhere else — the colour field, a muted mask, a bitmap tile, a zone's
role, an exact slider position, the calibration anchor — the payload's exact
value is restored. Rasters are placed beside the develop when it is read in (a
different file already under the name is left alone and the sidecar's copy
takes a `-2` name, which the status line says). A payload this build cannot
read is disclosed and the Camera Raw settings stand alone. The payload adds
roughly 15 KB for a full reverse-fit recipe and 80 KB per zone alpha; rasters
past a 6 MiB budget are left out and named by **Export .xmp beside the
photo**. Two smaller
changes ride with it: `ColorNoiseReduction` is now always written, so a photo
AutoShade shows without colour noise reduction no longer gets Lightroom's RAW
default of 25 on top; and a sky/land zone whose intent Lightroom stripped is
still recognised from the name the writer gives it (`sky`, `land`,
`sky · band 2/3`).

**A card with two layers (v1.19.4).** Lightroom has one develop, so the
settings it reads in the `.xmp` are the base layer's. A
[manual layer](#manual-layer-and-base-layer) that changes the picture is named
at the export as something Lightroom will not show; an empty one is not
mentioned. If you left the base layer untouched and made every adjustment on
the manual layer, Lightroom shows the photo unedited, and exporting over a
`.xmp` that is already there sets the adjustments in it back to neutral; the
export says so, in the window and on the command line. What Lightroom should
have, adjust on the base layer. AutoShade reads both layers back from its own
`.xmp`, with their masks. A mask whose pixels cannot be packed into the file is
named at the export; one that belongs to the manual layer reads "manual layer:"
before its name.

## Configure and use the AI features

**Settings** (the ⚙ button at the right end of the toolbar) has five pages,
listed on its left: **General** (language, theme, accent colour — these apply
at once), **Folders** (the delivery folder and the develop store), **AI
models** (the analysis model and the image model), **Advanced** (the Python
interpreter, the models folder and the segmentation helper) and **About** (the version, and
whether a newer one is out — [Check for updates](#check-for-updates)). The
**Save settings** button at the bottom of the Folders, AI models and Advanced
pages saves those three pages' fields together.

Open the **AI models** page to configure the two AI roles. The **analysis
model** answers every AI call except image generation: AI Analyze and its
revision rounds, AI adjust, the AI review (the visual judge, its
two-develop choice and the AI edit's instruction check), the AI edit,
the verifier, the style prompt and retouch spot detection. It runs either on your Claude subscription through
the signed-in `claude` CLI (**OAuth**, the default — the pictures go to the
CLI on its standard input, and a call counts against the subscription's
usage rather than a bill) or on an OpenAI-compatible API (**API**: a base
URL, a key and a model id that takes images; a model the endpoint's listing
says takes no images is flagged beside the picker). In API mode **API style**
says which request shape its calls use — **Auto** (the default) tries the
Responses API and, when the server answers 404 or 405 there, sends the same
call as a Chat Completion and remembers that until the app closes; **Chat
Completions** pins that shape for a server that serves only
`/chat/completions` (most OpenAI-compatible servers and local runners);
**Responses API** pins the original. A server that accepts the Chat shape but
not its structured-output contract gets the call again without it, and the
reply is read as the JSON the prompt asked for. The **image model** only
generates and edits images (reimagine, Generative Fill, AI edit), on an
OpenAI-compatible API or a ChatGPT subscription bridge. By default its edits
use OpenAI's `/images/edits`, which only some providers serve. **Image-gen API** →
**Custom** describes any other provider's edit call as a JSON template sent
to the same base URL with the same key — `"path"` is added to the base URL,
`"body"` is what is sent, with `{model}`, `{prompt}`, `{image}`,
`{image_data_url}`, `{mask}`, `{mask_data_url}`, `{width}`, `{height}`,
`{size}`, `{aspect_ratio}` and `{quality}` filled in (`{mask}` is white where the picture should
change). For Venice, write `"aspect_ratio": "{aspect_ratio}"`, which sends the picture's shape
(such as `3:2`): not every model there takes `auto`. A provider with no mask parameter gets `{marked}`, the picture with the painted area tinted red, as another image,
and `{marked_note}` after the prompt, which tells the model to change only the
red area; that is how an empty prompt (remove) still says where. A Workshop fill or Generate image that names a bench photo sends it
as `{reference}` (or `{reference_data_url}`), to put right after `{image}`, and the sentence saying what it is as `{reference_note}`
(after the prompt when the template has no slot); a template without `{reference}` refuses such a step before anything is spent. A lone
painted-area or reference entry is dropped, and its note left empty, when there is none. `"reply"` is `"image"` when the answer is the picture itself or a JSON
pointer to its base64 (default `/data/0/b64_json`). An optional `"models"` is the path that lists the models this
call takes, and **Fetch models** then offers those; for Venice, `"models": "/models?type=inpaint"`, because its
plain list names chat models only. The empty box shows an
example template to start from; the provider's own API reference says what
its path, field names and reply are, and the **Image-gen model** field holds
the model id that provider uses for edits. An empty template saves as OpenAI
standard. The answer is resized to the requested size when it has the same aspect, and
refused otherwise; either way only the painted area of the answer is kept.
The same template can come from `AUTOSHADE_IMAGE_GEN_ENDPOINT`. Under **Sign in
with ChatGPT** the bridge serves OpenAI's call, so the choice is hidden and a
saved template waits until the API option is chosen again.
**Fetch models** lists what the endpoint
serves; where the listing also says which reasoning tiers a model takes
(Venice, OpenRouter), the analysis model's **Reasoning effort** picker offers
that model's own tiers, says so beside it, and a model that takes none is
marked so that the field is left blank. The verifier step of the analysis
receives statistics and recipe data rather than image pixels.

**Sign in with ChatGPT.** The image role's other option uses a ChatGPT
subscription through a Codex bridge, CLIProxyAPI, that you install and run
yourself: download it from its GitHub releases, start it, sign in with your
ChatGPT account when it asks, and paste the `api-keys` value from its
configuration file into the **Bridge password** field. The bridge must be
running before an edit, or the call cannot connect. Generated images are
capped at about 1.5 MP by the subscription; for full-resolution edits use
the API option with a real key.

The same roles can be configured from the environment: `OPENAI_API_KEY` serves
the image (generation) role; `AUTOSHADE_ANALYSIS_PROVIDER`, `AUTOSHADE_ANALYSIS_MODEL`,
`AUTOSHADE_ANALYSIS_EFFORT`, `AUTOSHADE_ANALYSIS_API_FAMILY`, `AUTOSHADE_ANALYSIS_BASE_URL`
and `AUTOSHADE_ANALYSIS_API_KEY` the analysis role (the key only in API mode).
A settings file saved by an earlier version may still carry the image role's
old vision model, effort and API style; they load harmlessly, are ignored,
and drop out at the next save (`AUTOSHADE_OPENAI_MODEL`, `AUTOSHADE_IMAGE_EFFORT`
and `AUTOSHADE_IMAGE_API_FAMILY` are no longer read). Settings are saved in the per-user
`autoshade.local.json`; do not put real credentials in the repository. A
`./autoshade.local.json` in the current working directory may select
model/provider preferences but cannot supply API credentials, endpoints,
executable/script paths, or output destinations, so an opened photo folder
cannot become a credential or path override.

**Theme.** Settings also picks the desktop app's look: **Dark**, **Light**,
**Warm ink** or **Cool blue**, and an **Accent colour** (gold, teal, coral,
violet or green) for the main buttons and highlights. The choice is saved with
your preferences and applies at once.

**Python interpreter.** The AI sidecars run under a Python 3 that AutoShade
does not bundle. Settings carries a **Python interpreter** field with a
**Detect** button beside it; Detect looks in the standard install locations and
fills the field with the first one that actually RUNS — it executes
`--version` rather than trusting that a file exists, because a Mac without
developer tools has a `/usr/bin/python3` whose only behaviour is to offer to
install them. The macOS candidates, in order, are `/opt/homebrew/bin/python3`
(Apple-silicon Homebrew), `/usr/local/bin/python3` (Intel Homebrew), the
python.org framework at
`/Library/Frameworks/Python.framework/Versions/Current/bin/python3`, and
`/usr/bin/python3` last; you can also type a full path instead of pressing
Detect. Finding none is reported as such rather than leaving the field
silently unchanged. Blank means the platform default: `python` on Windows,
`python3` elsewhere.

The field matters most on macOS, where an app launched from Finder inherits no
shell environment and the variable below therefore cannot be set for it at all.

**Models folder.** Every local AI model (segmentation, denoise, depth, faces,
style) is downloaded once, on first use, into one folder. The **Models folder**
field on the same page chooses it: type a path or press **Browse…**, then
**Save settings**; the line under the field shows the folder in use. Blank
means `AUTOSHADE_WEIGHTS_DIR` when that is set, otherwise `weights/` beside the
scripts (inside a macOS `.app`, a `weights` folder in the develop store).
Changing it moves nothing: move the old folder's contents yourself, or the
models download again the next time each one is needed. A script in `python/`
or `scripts/` that you run by hand cannot read the Settings choice; it uses
`AUTOSHADE_WEIGHTS_DIR` when set and `python/weights` otherwise, so set the
variable to the same folder if you run them yourself.

| Variable | Effect |
|---|---|
| `AUTOSHADE_PYTHON` | The interpreter the sidecars are launched with. The same setting as the Settings field; a path saved there wins, and a blank field leaves the choice to this variable. |
| `AUTOSHADE_WEIGHTS_DIR` | Where every sidecar keeps downloaded model weights. The same setting as **Models folder** in Settings; a folder saved there wins, and a blank field leaves the choice to this variable. Defaults to `weights/` beside the scripts — except inside a macOS `.app`, where it defaults into the develop store, because the bundle is signed and read-only. Scripts run by hand read this variable too. |
| `AUTOSHADE_FACE_SCRIPT` | The face finder the Portraits panel runs (`python/face.py` beside the app by default) — set it to use a copy elsewhere, for instance one beside a Python that has `mediapipe`. |

All three are *destination* settings — they name a program to execute or a
directory to write into — so none may come from a `./autoshade.local.json`
sitting in the working directory. Only the environment or the per-user
settings file can supply them.

The side panel keeps the two AI paths apart: **AI generation & reverse-fit**
(Reimagine, Adjust generated image, Reverse-fit) and **AI analysis & auto
develop** (Analysis, Adjust the selected variant, Reference library).

- **Analyze:** choose **AI Analyze** under **AI analysis & auto develop** or
  run `autoshade analyze`.
  The vision advisor proposes bounded sliders and masks, a data-only verifier
  checks the proposal, and normal visual review may attempt one revision;
  `--deep` permits additional bounded rounds. Accepted output is saved as a
  normal develop; no `.xmp` is written until you export one. For a RAW, the model, the histogram it is given and the
  visual review all look at the RAW's neutral develop with the photo's
  calibration applied (camera-matched base curve, saved profile or Look, lens
  corrections) — the picture the result is applied to — not at the camera's
  embedded JPEG; if that develop cannot be made, the embedded preview is used
  and the rationale says so. A revision round shows the model its own previous
  answer rendered, and asks it to edit that answer. The model may set every develop control it can judge from
  the preview — tone, white balance, presence, the colour mixer, colour
  grading, the curves, sharpening and noise amounts, the manual lens trio,
  crop and straighten, local masks, and (since 2026-10-21) the post-crop
  vignette, grain, the Black & White treatment and the Calibration panel; a
  control it has no opinion on keeps your value. It never sets the sharpening
  radius/detail/mask, the noise-reduction shaping axes, chromatic aberration,
  de-fringe, Transform, HDR or the profile names: those are either structure
  its preview cannot show or the photographer's own setup.
- **How AI Analyze answers: it edits the controls.** AI Analyze (and
  `autoshade analyze` / `auto`, Normal's one-click looks, and AI adjust below)
  is ONE mechanism: the model changes the develop's CONTROLS — sliders, the
  colour mixer and grading, curves, and masks — and nothing else; the result
  is an ordinary develop you can read and keep tweaking by hand. No reverse
  fit runs. AI Analyze starts from the photo's initial develop, and what it
  makes replaces the card's develop, both layers of a card that has two; AI adjust starts from
  the selected card's current develop. The model is shown that start, its
  controls in a short readable list (only the values away from their
  defaults, each mask with its name, its kind and its adjustments; what a
  reverse fit made — a colour field, its zones — is named as "present, kept
  as is", never sent as data), and what each area of it measures now — the
  sky and the ground (or the whole frame when either is under 3% of it), and
  the main subject when it covers at least 5% and less than half of the
  frame: the brightness at five tonal points and the colour of its shadows,
  midtones and highlights. Your instruction — the Direction you typed, or the
  look of your reference library — is the brief, and Strength says how far to
  go. It answers EDITS relative to that start (every control it does not
  mention stays exactly as it was) and how each area or mask it touched
  should look afterwards, in the same numbers. A clause bound to a place or an
  object ("warm light only on the far mesas", "make the sign redder") becomes
  a MASK selecting it — an AI selection of the sky, the subject, the object
  under a point, a face, the eyes or the background, cut on your computer, or
  a linear or radial gradient — never a change to the whole picture. Your
  computer then renders the edits, MEASURES each area and mask against the
  look the model stated, and scales each control it edited up or down, each
  by its own amount, until the result gets there. Where the model's controls
  cannot get an area or a mask there (a slider already at its end, or a
  control that cannot give what is missing — saturation cannot turn a faded
  brown sign red), your computer brings its own: exposure, contrast,
  saturation, Temp, Tint and a colour tint inside a mask the model added, or
  a mask of its own for the sky when the global controls move the sky and
  the land together. Clarity, texture, dehaze, sharpening and noise
  reduction stay at the values the model chose; they change edges, which the
  measurement cannot judge. The rationale gives each control's factor,
  what your computer added, how far each area went and what is still short.
  A step stops before it clips more of the picture, puts a halo around a
  mask, leaves a seam where the photo itself has no edge, or carries an area
  past the look the model stated for it. An AI selection of an object keeps
  the body under the model's point: a sign without the poles it stands on.
  The model may give more points across the object, so a point that lands on
  one letter of a sign still selects the whole panel.
  When the reference library guides, its photos' own measured areas, mixed
  with the start by the Strength, are the numbers each area should reach: the
  model may depart from them only with a reason the rationale shows, and the
  scaling pushes toward them, so a reference is used, not just looked at.
  Then the result is checked against your whole instruction (with the
  references' words, numbers and, if you send them, pictures, and with the
  measured reading): first whether it was carried out, visibly and far
  enough for the Strength; separately, whether it has a technical defect
  (clipping, halos, banding, broken colour). When the check finds it short,
  or the measurement says an area is still short, the model starts again
  from that result — its sliders and masks as they now stand — with the
  check's findings, its hint and what each area still lacks, and changes only
  what the check named: further where it is short, back where it is overdone
  or flawed. Size words count both ways: "a little", "a bit" or "slightly"
  ask for a change you can see that is still small, and the check sends
  back one carried well past that; on an adjust, a change that spills onto
  something you did not name is sent back too. The check then looks at the
  new develop beside the one it
  revised and keeps the new one only when it carries out the instruction
  better. This repeats, each time from the best develop so far, up to 3
  times: a revision that is no better is thrown away and the next one tries
  a different way from the best; it stops as soon as the check accepts, and
  the best develop is the one delivered. So one analysis makes at most 8
  analysis-model calls with pictures. The develop is
  written into the sliders and saved whatever the check says; the check's
  score and critique are in the rationale. The slider-value analysis
  described above runs instead only on a card on AI-generated pixels and when
  the AI edit itself fails — the rationale says why. With **Send reference
  photos** on, the reference photos also go as pictures beside their
  measured numbers (measured once per library photo and cached in the
  develop store); off, they go as their look phrases and numbers.
- **Adjust the selected variant** (paid API)**:** the fold under Analysis. Type
  what to change on the card you are looking at ("darken the sky a little,
  warm the faces") and click **🤖 AI adjust**. It is the same mechanism as AI
  Analyze, started from this card's current develop — hand-edited,
  reverse-fitted or AI-analysed alike: the model changes the card's controls
  toward your request and keeps every other control as it is, your computer
  measures and scales the change, and the check and its revisions (up to 3)
  work as for Analyze, at most 8 analysis-model calls. When the card already
  has masks, and on every revision whose develop has masks, the model is also
  shown one picture of what each mask selects, so it can see a mask that
  takes in the wrong thing and fix its selection. The card's crop and
  straighten, its lens corrections, your own masks, the post-crop vignette,
  retouching, lens blur and a reverse fit's colour field and zones are kept
  as they are. It lands like an analysis: into the sliders, undoable, and as a
  new **✎** card when the selected card is a pristine **✨** one. On a card with
  [two layers](#manual-layer-and-base-layer) the model sees the picture both
  make and changes the layer you are adjusting; the other stays as it is. A card on
  AI-generated pixels is adjusted by the slider-value analysis: the model sees
  the card and its current settings and returns a complete set, which replaces
  those of the layer you are adjusting.
- **Reference library:** pick a folder of finished photos whose look you like
  (JPEG, TIFF or PNG exports — yours or anyone's) under **AI analysis & auto
  develop › Reference library**
  or run `autoshade library-build <folder>`. Each photo is measured from its
  pixels; the finished photos' own `.xmp` files are never read. Optionally
  pick a **RAW folder** (or pass `--raw-root DIR`): each finished photo's RAW
  is then found by its file name (`frame0264-final.jpg` → `frame0264.ARW`), the RAW's
  `.xmp` is developed, and only when that develop looks like the finished photo
  (mean colour difference ΔE ≤ 11) do its settings go to the model beside that
  reference. A sidecar that develops to a different picture — an older grade,
  or one later reworked in Photoshop — is ignored. So are the settings of an
  `.xmp` from AutoShade whose manual layer changes the picture: no one layer's
  numbers describe it. Tick **Write look phrases** (or
  pass `--describe`) to have a local model write a few phrases per photo about
  its grade, which go to the model beside each reference. A rebuild measures
  only new or changed photos. Each analysis guided by the library then
  searches it and gives the model up to 3 references (versions of one shot —
  an export and its re-edit — count once) as words, and — with
  **Also show the model the reference photos** — as pictures, one extra image
  each on every call. The **Style** control sets how closely they are followed:
  below 85 % they are a ceiling, at 85 % or above a target, and at 0 the library
  is not read (only the two switches that feed an analysis go grey; building
  stays available). A reference must be close to this photo in scene AND in
  light — the same kind of daylight, golden hour, dusk, night or overcast sky;
  when no finished photo is, the develop goes without references and its
  notes say so, rather than following a look made in other light. Your own
  finished version of the same frame always counts, whatever light you graded
  it into.
  `autoshade library-search <photo>` shows which references a develop would
  get, and why, with no paid call. Strength says how far the develop goes:
  it moves each area's target from the start toward the references' measured
  areas by that much, and the check asks whether the result went far enough
  for it; Direction adherence chooses Hint, Direct, or Brief wording when a
  Direction guides.
- **Library or Direction — one or the other:** an analysis is guided EITHER
  by your reference library OR by the Direction you type, never both. With the
  library, the Direction text is not sent; with the Direction, the library is
  not read and the Style control does nothing. The judge that reviews the
  finished frame is briefed on the same one aim.

  All three surfaces choose. Desktop: the **Guided by** switch above Direction
  (*Reference library* / *Direction*); the side not chosen is greyed out, and
  the choice is remembered. CLI: `--guide library|direction` on `analyze` and
  `auto`; omitted, a `--guidance` picks the direction and no `--guidance` picks
  the library, and `--guide library` together with `--guidance` is refused.
  Browser (`autoshade serve`): the **Guide** menu beside Direction, and for
  anything driving that HTTP API directly, the `POST /api/analyze` body takes an
  optional `guide` field (`"library"` or `"direction"`) resolved the same way,
  plus an optional `adherence` (0..1, default 0.65). A box dragged on the image
  is a local direction, so it always guides by the direction.
- **Reimagine:** enter a prompt under **AI generation & reverse-fit** or use
  `reimagine` to create a
  generated, lower-resolution target. `--fidelity high` (the default, and the
  GUI's mode) tells the model to re-develop the same photograph, not repaint
  it. The structural divergence **D** against the sent input is disclosed;
  `D ≥ 0.35` warns that a reverse-fit of that result will fall back to
  Atmosphere mode, and the opt-in `--fidelity-retry` (a GUI checkbox as well —
  off by default, it buys a second image) regenerates once and keeps the
  closer result. Use **Reverse-fit** or `match` to infer a deterministic recipe
  and apply it to the original RAW at full resolution.
  After a Reimagine lands, the app asks **Reverse-fit this AI result?** The
  dialog says what the fit does, repeats the result's **D** reading, and has a
  **From:** menu with the same cards as the reverse-fit fold's menu. It starts
  on the **▣ Original** card; **Automatic** is still in the list. A line names
  the reverse-fit strength step the fit will use; you change it in the fold.
  **Reverse-fit** (Enter) starts the same fit as the fold's button, and **Not
  now** (Esc) changes nothing. Tick **Don't ask again after generating** to stop
  the question; **Ask after each AI generation** at the foot of the
  **Generate whole image** fold turns it back on. An Adjust or a fill does not ask, and neither does Normal mode,
  which has no reverse-fit.

- **Adjust generated image** (paid API)**:** the fold directly after Reimagine
  under **AI generation & reverse-fit** edits the selected **✨ AI generated**
  card or its **✎** edit.
  It has its own prompt, remembered high/medium/low quality, and its own
  **🖌 Paint area** button, with a **🗑** once something is painted: every tool that takes a brush
  (Generative Fill, Heal, Clone Stamp and this fold) keeps a painted area of
  its own, and only that tool's verb reads it. With no strokes, enter what to
  change (for example, "make the sky bluer") and click **✨ Adjust** to edit
  the whole image. With strokes in this fold's area, only the painted area is
  regenerated; leave the prompt blank to remove what you painted. Hover
  over the button to see which area it will read. A blank
  prompt without strokes, another kind of card, or a running job disables it.
  The model sees this card's pixels under its current sliders and masks, both
  layers of a card that has two. Each
  adjust costs one gpt-image generation and lands as a new **✨** card at
  `<stem>.adjust.png` in the masters folder, then `<stem>.adjust-2.png`, and so on; the source
  card stays as it is. Crop and straighten are not carried over; set them on
  the new card.
  Adjusts can chain, and **Reverse-fit** reads the result just like any other
  generated card. Whole-image results report structural divergence **D** against
  the input actually sent. Reimagine continues to read the photo's negative.

Local denoise and segmentation do not need an API key. Their Python sidecars
resolve relative to the installed program tree, and downloaded weights are
kept in the local cache rather than committed to the repository.

## Privacy, trust, and paid-feature boundary

| Runs locally without an API key | Uses a configured AI role (analysis, or image generation) |
|---|---|
| Deterministic render and manual develop, including `apply` | Full vision-backed `analyze` / `auto` proposals and visual model review (analysis) |
| Local `match` inverse rendering | `match --style-prompt`, `--ai-judge`, or `--deep` |
| XMP read/write, masks, curves, and GUI sliders | Generative `reimagine` / `retouch` (image) |
| AI denoise (DRUNet on the RAW mosaic, SCUNet on baked sources), local BiRefNet/U²-Net, OneFormer, and SAM masks, and the MoGe-2 depth map behind Lens Blur | Automatic target detection in `heal` (analysis); a supplied mask works offline |
| Style indexing and retrieval | |

When the analysis model cannot answer, the advisor can fall back to its disclosed histogram
heuristic, which is not equivalent to the full vision-backed feature; the
desktop app's status line then says that no AI edit was made, and that result
is never saved automatically. A key outside the response schema in the model's
reply is dropped and named in the rationale rather than failing the proposal. The
analysis model defaults to the signed-in `claude` CLI over OAuth, so it does
not require an API key, although provider-backed operations may still consume a
subscription or incur charges.

Photos leave the machine only for AI operations the user requests through a
configured provider. The verifier receives recipe, EXIF, histogram, clipping,
and rationale data—not pixels—and Responses request bodies set `store:false`.
The local web UI binds to loopback only, checks Host/Origin and cross-site
requests, requires a fresh per-run session token for state changes, disables API
caching, and denies framing. By default, AutoShade keeps the source library
read-only. If the configured Delivery folder is inside or above a photo's
folder, that delivery subtree is intentionally writable; Settings warns when
this removes the folder's protection. A relative Delivery folder such as the
default `./out` is not: run from inside a photo's folder, `./out` lands inside
the photos and the write is refused, so run AutoShade from another folder or
pass `-o` with a folder outside the photos. "Export .xmp beside the photo" is
the separate, confirmed per-photo sidecar exception.

The desktop app asks GitHub, at most once a day, whether a newer AutoShade is
out. That request carries the program's name and version and nothing of yours
— no photo, no file name, no setting, no identifier — and it can be turned
off ([Check for updates](#check-for-updates)).

The Delivery folder holds exports only. The full-resolution images AI denoise,
stacking, heal, clone, fill and AI edits produce — the masters their cards are
built on — live in a `masters` folder inside the develop store, so cleaning out
the Delivery folder never breaks a card. Settings → Folders → **Develop store** shows
that folder and opens it; delete a card before deleting its master. Masters
made before v1.12.0 stay where they were written. If one of those is deleted,
a ▣ Original card that used it goes back to the photo file itself and says so,
and any other card built on it has nothing left to show and can be deleted.

## Check for updates

**Settings → About** has an **Updates** row (v1.18.5). It says what the last
check found — that you have the latest version, or that a newer one is
available — and **Check now** asks at once. When a newer version is out,
**Open the download page** opens that version's release page in your browser,
and **Skip this version** stops the automatic check mentioning that version
again (the row still shows it). AutoShade never downloads or installs an
update itself: upgrading is the installer or the archive from the release
page.

With **Check for updates automatically** ticked — it is by default — the
desktop app asks once after its window is up, in the background, and at most
once a day. A check that finds a newer version says so in one notice; a check
that cannot reach GitHub says nothing.

What is sent: one request to GitHub for this project's latest release. It
carries the program's name and version and nothing else — no photo, no file
name, no setting and no identifier.

To turn the automatic check off, untick the box, or set the environment
variable `AUTOSHADE_NO_UPDATE_CHECK` to any non-empty value; with it set the
box is shown unticked and greyed. **Check now** still asks when you press it.
The command line and the web UI never check.

## Install, upgrade, and uninstall on Windows

`AutoShade-Setup-<version>.exe` installs for the current user, needs no
administrator rights, and puts the program in
`%LOCALAPPDATA%\Programs\AutoShade` unless you choose another folder. Two
tasks are offered and both start unticked: a desktop shortcut, and adding the
install directory to your user `PATH` so `autoshade` works from any new
terminal (already-open terminals keep the environment they started with).

**Upgrading.** Run the newer installer; there is nothing to uninstall first.
The welcome page tells you which version it found and which one it is about to
put there. It installs into the SAME directory as the existing install, even if
that is not the default one, replaces every program file, and leaves one entry
in Programs and Features, one `PATH` entry and one set of Start Menu shortcuts
rather than a second copy of each. Two things it does not touch: the model
weights under `python\weights` inside the install folder (or in the folder
**Models folder** names, which setup never touches at all), which are a
multi-gigabyte download the AI sidecars fetch on first use, and your develop
store in `%LOCALAPPDATA%\autoshade`, which holds your edits, thumbnails and
reference library. If AutoShade is running, setup closes it before replacing its
files and does not start it again afterwards.

Running an OLDER installer over a newer install is refused, with a message
naming both versions. Uninstall first if you really mean to go back.

**Uninstalling.** There are two ways in, and they do the same thing: the
AutoShade entry in **Settings → Apps → Installed apps** (Programs and
Features), or 「Uninstall AutoShade」 in the AutoShade Start Menu
folder. Either one removes the program files, the shortcuts, the `PATH` entry
it added and the registry entry — and then asks one question: whether to
delete the downloaded model weights and your develop store as well. The
question names how large each one is, and **No, keep them** is the default
button. Keep them if you might install AutoShade again: the weights are a large
download and the store is your work. The install folder is left in place when
you keep them, because it is where the weights live; it is removed entirely
when you delete them.

**Silently.** For a scripted install, upgrade or rollout:

```text
AutoShade-Setup-<version>.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
AutoShade-Setup-<version>.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /DIR="D:\Apps\AutoShade" /TASKS="addtopath"
```

The first form upgrades an existing install in place; `/DIR=` and `/TASKS=` only
matter for a first install. A refused downgrade exits with a non-zero code and
writes the reason to the log; add `/LOG="path"` to keep one.

To uninstall without any window, run `unins000.exe` from the install directory:

```text
unins000.exe /VERYSILENT /SUPPRESSMSGBOXES
unins000.exe /VERYSILENT /SUPPRESSMSGBOXES /DELETEDATA=1
```

The first keeps the model weights and the develop store — the same answer
the dialog defaults to. The second deletes both and removes the install folder
with them.

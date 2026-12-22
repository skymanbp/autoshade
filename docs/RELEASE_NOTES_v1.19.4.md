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

待填: the release step replaces this line with this release's own runs.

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
  Saturation at −100 turns a reverse-fitted photo black and white, and every
  slider changes a filled-in area along with the rest of the photo.
- **It happens by itself.** A reverse fit lands as a base layer with an empty
  manual layer over it, and a fill gives its card the same two layers. The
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
  layer.
- A change on the manual layer no longer calls for a new fill. After a large
  change to the base layer, fill again.

## Lightroom

An exported `.xmp` gives Lightroom the base layer. A manual layer that changes
the picture is named at the export as something Lightroom will not show, so
make the adjustments Lightroom should have on the base layer. AutoShade reads
both layers back from its own `.xmp`.

## Also changed

- **AI adjust** changes the layer you are adjusting and keeps the other.
- On a card whose pixels are an AI image, the **Lens** fold no longer offers
  the camera's lens corrections, and says why. A choice made there was lost
  when the photo was saved and opened again.

## Compatibility

A card with two layers cannot be opened by v1.19.3 or earlier. An `.xmp`
exported from one still reads there, as the base layer alone. Cards with one
layer are written exactly as before and draw the same picture. No command or
option is added or removed; `match` and `analyze` write a develop with one
layer, and `apply` draws either kind.

## Gates

待填: the release step replaces this line with this release's own runs.

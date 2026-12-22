use super::*;
use crate::recipe::{EditRecipe, LocalAdjustment};

/// The mask pass with a memory of the frame of its own, opened and closed
/// round it as the develop does round its own (`develop_from_masks`).
fn apply_masks(data: &mut [[f32; 3]], w: usize, h: usize, r: &EditRecipe, rasters: &MaskRasterSnapshot, frame: MaskFrame<'_>, film: FilmScale) {
    let mut chain = MaskChain::open(data, (w, h), r, rasters, frame, film);
    super::apply_masks(data, w, h, r, rasters, frame, film, &mut chain);
    chain.close(r.masks.len(), data);
}

// The tests themselves, in parts under tests/: each file is spliced in here
// by include!, so its items are items of this module and every test keeps
// its name and its path. The order is the order the old file had.
include!("tests/sources_and_base_look.rs");
include!("tests/tone_and_colour.rs");
include!("tests/local_wb_and_colour_management.rs");
include!("tests/geometry_and_lens.rs");
include!("tests/radial_and_bitmap_masks.rs");
include!("tests/orientation_and_shift.rs");
include!("tests/brush.rs");
include!("tests/coverage_and_ramps.rs");
include!("tests/dehaze_texture_clarity.rs");
include!("tests/local_effects_and_hsl.rs");
include!("tests/budgets_and_refine.rs");
include!("tests/raw_matrix_and_ca.rs");
include!("tests/ai_masks_and_cfa.rs");
include!("tests/pixel_layers.rs");
include!("tests/lens_blur.rs");
include!("tests/canvas_start.rs");
include!("tests/as_shot.rs");
include!("tests/baked_masters.rs");
include!("tests/mask_raster_frame.rs");
include!("tests/mask_band.rs");
include!("tests/mask_band_frame.rs");
include!("tests/mask_memo.rs");
include!("tests/colour_field_rows.rs");
include!("tests/mask_band_memo.rs");
include!("tests/two_layer_develop.rs");

//! GPU rendering for per-pixel fit candidates. CPU scoring consumes the same RGB8 grid.

mod device;

use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use image::DynamicImage;

use crate::recipe::{EditRecipe, ValidatedRecipe};

const NO_LUT: u32 = u32::MAX;
const MAX_PIXELS: usize = (crate::fit::ANALYZE_EDGE * crate::fit::ANALYZE_EDGE) as usize;

thread_local! {
    static FIT_GPU: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// Select the preview device for solves started on this worker. The solve
/// captures it before dispatching parallel renders. Other callers keep the CLI default.
pub fn with_fit_gpu<T>(enabled: bool, run: impl FnOnce() -> T) -> T {
    struct Restore(Option<bool>);
    impl Drop for Restore {
        fn drop(&mut self) {
            FIT_GPU.set(self.0);
        }
    }
    let _restore = Restore(FIT_GPU.replace(Some(enabled)));
    run()
}

// Scalar words in the storage layout of preview.wgsl's Recipe.
type Parameters = [u32; 11];

pub(crate) struct GpuMatch {
    worker: &'static device::Worker,
    buffers: OnceLock<anyhow::Result<device::Buffers>>,
    pixels: Vec<[f32; 3]>,
    width: u32,
    requested: AtomicUsize,
    rendered: AtomicUsize,
}

impl GpuMatch {
    pub(crate) fn for_fit(source: &DynamicImage) -> Option<Self> {
        let enabled = FIT_GPU.get().unwrap_or_else(|| {
            crate::config::live_env_os("AUTOSHADE_FIT_GPU").is_some_and(|v| v == "1")
        });
        if !enabled {
            return None;
        }
        Self::new(source).inspect_err(|err| eprintln!("fit GPU: {err:#}; using CPU")).ok()
    }

    fn new(source: &DynamicImage) -> anyhow::Result<Self> {
        static WORKER: OnceLock<anyhow::Result<device::Worker>> = OnceLock::new();
        let area = u64::from(source.width()) * u64::from(source.height());
        anyhow::ensure!((1..=MAX_PIXELS as u64).contains(&area), "unsupported preview size");
        let worker = WORKER.get_or_init(|| device::guarded(device::Worker::new))
            .as_ref().map_err(|err| anyhow::anyhow!("{err:#}"))?;
        worker.check_error()?;
        // Float previews retain the same over-range values as develop_preview.
        let pixels: Vec<[f32; 3]> = match source.as_rgb32f() {
            Some(pixels) => pixels.pixels().map(|pixel| pixel.0).collect(),
            None => crate::fit::pixels_of(source),
        };
        anyhow::ensure!(pixels.iter().flatten().all(|v| v.is_finite()), "non-finite preview");
        Ok(Self {
            worker,
            buffers: OnceLock::new(),
            pixels,
            width: source.width(),
            requested: AtomicUsize::new(0),
            rendered: AtomicUsize::new(0),
        })
    }

    /// A missing result means the caller should use the existing CPU renderer.
    pub(crate) fn render(&self, recipe: &EditRecipe) -> Option<Vec<[f32; 3]>> {
        self.requested.fetch_add(1, Relaxed);
        if self.worker.check_error().is_err() || !eligible(recipe) {
            return None;
        }
        let mut luts = Vec::with_capacity(super::LUT_N);
        let params = parameters(recipe, self.width, &mut luts);
        let rendered = self.worker.run(|| {
            let buffers = self.buffers.get_or_init(|| self.worker.prepare(&self.pixels));
            self.worker.render(buffers.as_ref().map_err(|err| anyhow::anyhow!("{err}"))?, &params, &luts)
        });
        let pixels = rendered.inspect_err(|err| eprintln!("fit GPU: {err:#}; using CPU")).ok()?;
        self.rendered.fetch_add(1, Relaxed);
        Some(pixels.iter().enumerate().map(|(pos, packed)| {
            let [r, g, b, flag] = packed.to_le_bytes();
            let rgb = if flag == 0 { [r, g, b] } else { boundary_pixel(&self.pixels, pos, recipe, params, &luts) };
            rgb.map(|v| v as f32 / 255.0)
        }).collect())
    }
}

// GPU fused arithmetic can cross an RGB8 half-step. Use the renderer's own
// operations and the very same LUTs for the pixels the shader flagged.
fn boundary_pixel(source: &[[f32; 3]], pos: usize, recipe: &EditRecipe, params: Parameters, luts: &[f32]) -> [u8; 3] {
    let mut pixel = source[pos];
    if params[4] != NO_LUT {
        let wb = &luts[params[4] as usize..];
        for (channel, lut) in pixel.iter_mut().zip(wb.chunks_exact(super::LUT_N)) {
            *channel = super::sample_lut(lut, *channel);
        }
    }
    if params[9] != NO_LUT {
        let w = params[10] as usize;
        let (cx, cy) = ((w - 1) as f32 * 0.5, (source.len() / w - 1) as f32 * 0.5);
        let (dx, dy) = ((pos % w) as f32 - cx, (pos / w) as f32 - cy);
        let radius = (dx * dx + dy * dy).sqrt() / (cx * cx + cy * cy).sqrt().max(1.0);
        let gain = super::sample_lut(&luts[params[9] as usize..][..super::LUT_N], radius);
        if (gain - 1.0).abs() >= 1e-6 {
            let (dec, enc) = super::transfer_luts();
            pixel = pixel.map(|c| super::sample_lut(enc, super::sample_lut(dec, c) * gain));
        }
    }
    if params[0] != NO_LUT {
        let tone = &luts[params[0] as usize..][..super::LUT_N];
        let old = super::luma601(&pixel);
        super::scale_chroma(&mut pixel, old, super::sample_lut(tone, old));
    }
    for (value, &offset) in pixel.iter_mut().zip(&params[1..4]) {
        if offset != NO_LUT {
            *value = super::sample_lut(&luts[offset as usize..][..256], *value);
        }
    }
    if params[5] != NO_LUT {
        super::colour::hsl_adjustment(&recipe.hsl)(&mut pixel);
    }
    if params[6] != NO_LUT {
        super::colour::grade_adjustment(&recipe.color_grade)(&mut pixel);
    }
    let (sat, vib) = (recipe.saturation / 100.0, recipe.vibrance / 100.0);
    if sat != 0.0 || vib != 0.0 {
        pixel = super::apply_sat_vibrance(pixel[0], pixel[1], pixel[2], sat, vib);
    }
    pixel.map(super::to_u8)
}

impl Drop for GpuMatch {
    fn drop(&mut self) {
        let rendered = *self.rendered.get_mut();
        eprintln!("fit GPU: {}, {rendered} GPU previews, {} CPU fallbacks",
            self.worker.name, *self.requested.get_mut() - rendered);
    }
}

/// Compare all unimplemented controls against the CPU model's neutral recipe.
/// New controls fall back automatically whenever they depart from their default.
fn eligible(recipe: &EditRecipe) -> bool {
    if recipe.renders_grayscale() || *ValidatedRecipe::new(recipe) != *recipe {
        return false;
    }
    let neutral = EditRecipe::default();
    let mut other = recipe.clone();
    other.exposure_ev = 0.0;
    other.contrast = 0.0;
    other.highlights = 0.0;
    other.shadows = 0.0;
    other.whites = 0.0;
    other.blacks = 0.0;
    other.tone_curve.clear();
    // The source already carries camera colour and geometry. The tone and
    // vignette LUTs below still read the original recipe, including its profile.
    other.strip_baked_start();
    other.lens_profile_vignetting_scale = neutral.lens_profile_vignetting_scale;
    other.lens_vignette = neutral.lens_vignette;
    other.lens_vignette_mid = neutral.lens_vignette_mid;
    other.red_curve.clear();
    other.green_curve.clear();
    other.blue_curve.clear();
    other.saturation = 0.0;
    other.vibrance = 0.0;
    other.temperature_k = None;
    other.tint = 0.0;
    other.hsl = Default::default();
    other.color_grade = Default::default();
    // Schema version, anchors and fit diagnostics do not alter pixels.
    other.version = neutral.version;
    other.as_shot_k = None;
    other.as_shot_tint = None;
    other.rationale.clear();
    other.confidence = 0.0;
    other == neutral
}

fn parameters(recipe: &EditRecipe, width: u32, luts: &mut Vec<f32>) -> Parameters {
    let mut append = |values: Vec<f32>| {
        let offset = luts.len() as u32;
        luts.extend(values);
        offset
    };
    let tone = if recipe.has_tone_work() { append(super::tone::build_tone_lut(recipe)) } else { NO_LUT };
    let [red, green, blue] = [&recipe.red_curve, &recipe.green_curve, &recipe.blue_curve]
        .map(|points| if points.is_empty() { NO_LUT } else { append(super::tone::curve_lut(points)) });
    let law = super::WbLaw::of(recipe);
    let gains = law.gains(law.point_of(recipe));
    let wb = if gains.iter().all(|g| (g - 1.0).abs() < 1e-3) {
        NO_LUT
    } else {
        let offset = luts.len() as u32;
        luts.extend(super::colour_gain_luts(gains).into_iter().flatten());
        offset
    };
    let hsl = &recipe.hsl;
    let mixer = if hsl.is_neutral() { NO_LUT } else {
        let offset = luts.len() as u32;
        for (i, center) in super::HSL_CENTERS.into_iter().enumerate() {
            luts.extend([center, hsl.hue[i], hsl.saturation[i], hsl.luminance[i]]);
        }
        offset
    };
    let cg = &recipe.color_grade;
    let grade = if cg.is_neutral() { NO_LUT } else {
        let offset = luts.len() as u32;
        luts.extend([
            cg.balance, cg.blending,
            cg.shadow_hue, cg.shadow_sat, cg.shadow_lum,
            cg.midtone_hue, cg.midtone_sat, cg.midtone_lum,
            cg.highlight_hue, cg.highlight_sat, cg.highlight_lum,
            cg.global_hue, cg.global_sat, cg.global_lum,
        ]);
        offset
    };
    let vignette = if let Some(gains) = super::develop::vignette_gain_lut(recipe) {
        let offset = luts.len() as u32;
        let (dec, enc) = super::transfer_luts();
        luts.extend(gains);
        luts.extend_from_slice(dec);
        luts.extend_from_slice(enc);
        offset
    } else { NO_LUT };
    [tone, red, green, blue, wb, mixer, grade,
        (recipe.saturation / 100.0).to_bits(), (recipe.vibrance / 100.0).to_bits(), vignette, width]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recipe::{ColorGrade, CurvePoint, Hsl};

    #[test]
    fn unsupported_controls_use_cpu() {
        assert!(eligible(&EditRecipe { contrast: 12.2, saturation: 18.0, as_shot_k: Some(5350.0), ..Default::default() }));
        assert!(!eligible(&EditRecipe { clarity: 10.0, ..Default::default() }));
        assert!(!eligible(&EditRecipe { convert_to_grayscale: true, ..Default::default() }));
        assert!(eligible(&EditRecipe { temperature_k: Some(6000.0), ..Default::default() }));
    }

    #[test]
    #[ignore = "requires a native hardware GPU"]
    fn hardware_matches_cpu_preview() {
        let source = DynamicImage::ImageRgb32F(image::ImageBuffer::from_fn(257, 191, |x, y| {
            // Saturation 58.6 puts green on an RGB8 rounding boundary.
            if x == 0 && y == 0 {
                return image::Rgb([103.0, 193.0, 212.0].map(|v| v / 255.0));
            }
            image::Rgb([x as f32 / 210.0, (x * y % 251) as f32 / 250.0, y as f32 / 192.0])
        }));
        let recipes = [
            EditRecipe::default(),
            EditRecipe { hsl: Hsl { hue: [15.0; 8], ..Default::default() }, ..Default::default() },
            EditRecipe { exposure_ev: 0.4, contrast: 12.2, saturation: 18.0, ..Default::default() },
            EditRecipe {
                exposure_ev: -0.7,
                saturation: -32.0,
                vibrance: 20.0,
                base_curve: vec![[0.0, 0.0], [0.5, 0.47], [1.0, 1.0]],
                red_curve: vec![CurvePoint { input: 128, output: 180 }],
                green_curve: vec![CurvePoint { input: 96, output: 72 }],
                ..Default::default()
            },
            EditRecipe { saturation: 58.6, ..Default::default() },
            EditRecipe { as_shot_k: Some(5200.0), temperature_k: Some(6300.0), tint: -9.0, ..Default::default() },
            EditRecipe {
                as_shot_k: Some(5200.0), temperature_k: Some(6300.0), tint: -9.0, exposure_ev: 0.6,
                red_curve: vec![CurvePoint { input: 128, output: 141 }],
                green_curve: vec![CurvePoint { input: 164, output: 152 }],
                blue_curve: vec![CurvePoint { input: 73, output: 90 }],
                hsl: Hsl {
                    hue: [8.0, -2.0, 0.0, -30.0, 6.0, 2.0, 12.0, -35.0],
                    saturation: [20.0; 8], luminance: [-6.0; 8],
                },
                color_grade: ColorGrade {
                    shadow_hue: 35.0, shadow_sat: 20.0, midtone_lum: 7.0, highlight_lum: -16.0,
                    global_hue: 205.0, global_sat: 9.0, blending: 30.0, balance: 20.0, ..Default::default()
                },
                vibrance: 8.0, ..Default::default()
            },
        ];
        let gpu = GpuMatch::new(&source).expect("hardware GPU");
        assert!(gpu.render(&EditRecipe { clarity: 10.0, ..Default::default() }).is_none());
        assert!(gpu.buffers.get().is_none());
        for (index, recipe) in recipes.iter().enumerate() {
            let expected = crate::fit::pixels_of(&super::super::develop_preview(&source, recipe));
            let observed = gpu.render(recipe).expect("GPU readback");
            assert_eq!(observed.len(), expected.len());
            for (pos, (actual, wanted)) in observed.iter().zip(&expected).enumerate() {
                assert_eq!(actual, wanted, "candidate {index}, pixel {pos}");
            }
        }
    }
}

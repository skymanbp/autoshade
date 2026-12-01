//! What the me6-2026-09 Lightroom export pack measured, held without the
//! pack: the shipped LINEAR warp against the half-coverage line the pack's
//! twelve gradients put down. The pack, its producer (which rendered all 46
//! sidecars) and the script that measured them left the project on
//! 2026-11-30, when the pack was no longer on the project's machine; the
//! numbers below are constants and need no fixture.

/// The shipped LINEAR warp reproduces the pack's measured half-coverage line.
///
/// Group B's twelve gradients put Lightroom's α = ½ contour at
/// t = 0.5411 (the six vertical ones) and t = 0.5459 (the six horizontal),
/// against t = ½ for a plain Hermite smoothstep — +34.2 px and +38.2 px on an
/// 832 px handle span, identical across the three positions and across the
/// lens-correction twins. [`super::LINEAR_FALLOFF_WARP`] is the exponent that
/// closes it, and this is the arithmetic that ties the constant to the
/// measurement: `smoothstep(t^q) = ½` at `t = ½^(1/q)`.
///
/// No fixture: the twelve numbers are constants, so this runs everywhere.
///
/// MUTATION THIS CATCHES: set `LINEAR_FALLOFF_WARP` back to 1.0 and the
/// crossing returns to 0.5000, 0.041 away from the vertical gradients' mean.
#[test]
fn the_shipped_linear_warp_lands_on_the_packs_measured_half_coverage() {
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if super::linear_coverage(mid, super::LINEAR_FALLOFF) < 0.5 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let t50 = 0.5 * (lo + hi);
    // The two axes' means and the 0.0092 between-gradient spread the twelve
    // gradients measured: the engine must sit inside that instrument, not just
    // near it.
    for (axis, measured) in [("vertical", 0.5411f32), ("horizontal", 0.5459)] {
        assert!(
            (t50 - measured).abs() < 0.01,
            "{axis} gradients measured t50 {measured}, the shipped profile crosses at {t50:.4}"
        );
    }
    // …and the unwarped smoothstep does NOT, which is what made the warp
    // necessary rather than cosmetic.
    assert!(
        (0.5f32 - 0.5411).abs() > 0.01,
        "premise: an unwarped smoothstep would already be inside the instrument"
    );
}

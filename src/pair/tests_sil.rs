//! A's silhouette read from A's light with a coarse guide, and the contour
//! measure between two silhouettes.

use super::align::img::distance;
use super::fixtures::{generate, Spec};
use super::silhouette::{contour_raised, silhouette};

/// A segmenter's mask as the real one comes: the true ground grown 14 px
/// into the sky, its edge blurred over ±8 px, and a disc of "ground" cut
/// around a point of sky (a star). Read from A's light, the silhouette
/// falls back on the true sky line — fewer than one pixel in error per
/// pixel of border — and the disc is sky again. Catches: the guide's border
/// taken as the area's (a fill band and a safe margin counted from a line
/// tens of px off), or an isolated blob of the guide kept.
#[test]
fn pair_silhouette_reads_the_border_from_the_picture_not_the_guide() {
    let fx = generate(&Spec::default());
    let a = &fx.pair.a;
    let (w, h) = (a.w, a.h);
    let ground_true: Vec<bool> = fx.truth.sky_a.v.iter().map(|&s| s < 0.5).collect();
    let to_ground = distance(&ground_true, w, h);
    // The grown, blurred guide.
    let mut guide: Vec<f32> = to_ground.iter().map(|&d| ((14.0 + 8.0 - d) / 16.0).clamp(0.0, 1.0)).collect();
    // A star of ground high in the sky.
    let star = (0..w * h).find(|&k| k / w == h / 8 && k % w == w / 2).unwrap();
    assert!(!ground_true[star], "the star is in the sky");
    for (k, g) in guide.iter_mut().enumerate() {
        let (dx, dy) = ((k % w) as f32 - (star % w) as f32, (k / w) as f32 - (star / w) as f32);
        if dx.hypot(dy) <= 6.0 {
            *g = 1.0;
        }
    }
    let guided: Vec<bool> = guide.iter().map(|&v| v >= 0.5).collect();
    let read = silhouette(a, &guide);
    let wrong = |m: &[bool]| (0..w * h).filter(|&k| m[k] != ground_true[k]).count();
    let border = (0..w * h).filter(|&k| k % w + 1 < w && ground_true[k] != ground_true[k + 1] || k + w < w * h && ground_true[k] != ground_true[k + w]).count();
    eprintln!("border {border} px; wrong: guide {}, read {}", wrong(&guided), wrong(&read));
    assert!(wrong(&guided) > 10 * border, "the guide is far off: {}", wrong(&guided));
    assert!(wrong(&read) < border, "the read silhouette: {} wrong over {border} px of border", wrong(&read));
    assert!(!read[star], "the star is sky again");
}

/// Two silhouettes, one moved 3 px right and 3 px down (4.24 px): the
/// raised outline's contour distance is the move's part across each edge —
/// 3 px on a level or upright edge, less on a slope along the move, never
/// more than 4.24 px (± the 1 px a border pixel sits on one side) — so its
/// median lies in 2..=4.3 px and its p90 at most 5.3 px; a silhouette
/// against itself is 0.
#[test]
fn pair_contour_measures_the_distance_between_silhouettes() {
    let fx = generate(&Spec::default());
    let (w, h) = (fx.pair.a.w, fx.pair.a.h);
    let a: Vec<bool> = fx.truth.sky_a.v.iter().map(|&s| s < 0.5).collect();
    let b: Vec<bool> = (0..w * h).map(|k| k >= 3 * w && k % w >= 3 && a[k - 3 * w - 3]).collect();
    let covered = vec![true; w * h];
    let same = contour_raised(&a, &a, &covered, w, h).expect("a raised outline");
    let moved = contour_raised(&a, &b, &covered, w, h).expect("a raised outline");
    eprintln!("same {same:?}, moved {moved:?}");
    assert_eq!(same.median, 0.0);
    assert!((2.0..=4.3).contains(&moved.median) && moved.p90 <= 5.3, "{moved:?}");
}

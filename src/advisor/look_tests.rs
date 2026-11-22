//! The area measurement against `src/fixtures/stmt-golden.json`, the
//! numbers the numpy prototype computes for a closed-form 96x64 frame.

use super::*;

const W: usize = 96;
const H: usize = 64;

fn golden() -> serde_json::Value {
    serde_json::from_str(include_str!("../fixtures/stmt-golden.json")).expect("the golden parses")
}

/// The golden's frame, from its own integer formulas: a sky that brightens to
/// the right over a darker ground, and a soft sky mask (255 above row 30, 0
/// below row 40, an integer ramp between).
fn frame() -> (Vec<[u8; 3]>, Vec<u8>) {
    let mut rgb = Vec::with_capacity(W * H);
    let mut sky = Vec::with_capacity(W * H);
    for y in 0..H as i32 {
        for x in 0..W as i32 {
            let px = if y < 36 {
                [60 + x + (y * 2) % 23, 70 + (x * 5) / 4 + y % 17, 120 + x / 2 + (y * 3) % 29]
            } else {
                [8 + (x * 3 + y * 5) % 61, 10 + (x * 2 + y * 7) % 53, 6 + (x * 5 + y * 3) % 47]
            };
            rgb.push(px.map(|c| c as u8));
            sky.push(((40 - y) * 255 / 10).clamp(0, 255) as u8);
        }
    }
    (rgb, sky)
}

/// One row of sky: 1.6 % of the frame.
fn thin_sky() -> Vec<u8> {
    (0..W * H).map(|i| if i < W { 255 } else { 0 }).collect()
}

fn weights(mask: &[u8]) -> Vec<f32> {
    mask.iter().map(|&m| f32::from(m) / 255.0).collect()
}

fn nums(v: &serde_json::Value) -> Vec<f64> {
    v.as_array().expect("an array").iter().map(|x| x.as_f64().expect("a number")).collect()
}

fn close(what: &str, got: f64, want: f64, tol: f64) {
    assert!((got - want).abs() <= tol, "{what}: got {got:.4}, the golden says {want:.4} (tolerance {tol})");
}

/// Every number of `measured` (one area per golden key) within `tol_l` for L*
/// and the centres, `tol_ab` for (a*, b*).
fn assert_measured(case: &str, areas: &[Area], lab: &[[f32; 3]], golden: &serde_json::Value, tol_l: f64, tol_ab: f64) {
    let want = golden.as_object().expect("measured");
    assert_eq!(areas.len(), want.len(), "{case}: the areas");
    for area in areas {
        let g = &want[area.name.as_str()];
        let got = measure(lab, &area.weight);
        let tag = |k: &str| format!("{case} {} {k}", area.name.as_str());
        close(&tag("share"), f64::from(got.share), g["share"].as_f64().unwrap(), 1e-3);
        for (k, w) in nums(&g["L"]).iter().enumerate() {
            close(&tag(&format!("L[{k}]")), f64::from(got.l[k]), *w, tol_l);
        }
        for (k, w) in nums(&g["centres"]).iter().enumerate() {
            close(&tag(&format!("centre[{k}]")), f64::from(got.centres[k]), *w, tol_l);
        }
        for (k, band) in ["ab_shadows", "ab_mids", "ab_highlights"].iter().enumerate() {
            for (c, w) in nums(&g[*band]).iter().enumerate() {
                close(&tag(&format!("{band}[{c}]")), f64::from(got.ab[k][c]), *w, tol_ab);
            }
        }
    }
}

/// The case's frame measured in its areas: the anchors and the bands as the
/// golden says.
fn assert_case(key: &str, mask: &[u8]) {
    let g = golden();
    let case = &g[key];
    let (rgb, _) = frame();
    let lab = lab_of_rgb8(&rgb);
    let areas = areas_of(&weights(mask));
    assert_measured(key, &areas, &lab, &case["measured"], 0.05, 0.05);
}

/// The two-area case: a soft sky over a ground, each measured.
///
/// MUTATION: use the unweighted quantile (every pixel weight 1 in
/// `weighted_quantiles`) — the sky's and the ground's anchors collapse onto the
/// frame's and `measured` goes red.
#[test]
fn the_two_area_frame_is_measured_as_the_golden_says() {
    let (_, sky) = frame();
    assert_case("two_areas", &sky);
}

/// The one-area case: one row of sky (1.6 % of the frame) is too small to
/// state, so the whole frame is ONE area named "frame".
///
/// MUTATION: compare the sky share with `SMALLEST_AREA` only on one side (or
/// drop the rule) — two areas come back and the case's area count goes red.
#[test]
fn a_sliver_of_sky_makes_the_whole_frame_one_area() {
    assert_case("one_area", &thin_sky());
    let areas = areas_of(&weights(&thin_sky()));
    assert_eq!(areas.len(), 1);
    assert_eq!(areas[0].name, AreaName::Frame);
    assert!(areas[0].weight.iter().all(|&w| w == 1.0));
}

/// The subject area: its own area at or above `SMALLEST_SUBJECT`, the rest
/// split into sky and ground (or one background), the weights summing to 1;
/// below the share, or as the whole frame, it is not an area at all.
///
/// MUTATION: skip the share filter — the sliver case gains a subject; raise
/// `LARGEST_SUBJECT` back toward the whole frame — the 0.79 case gains a
/// subject; drop
/// the `(1 - subject)` factor from the sky — the weights no longer sum to 1.
#[test]
fn the_subject_is_its_own_area_only_above_its_share() {
    let n = 100;
    let sky: Vec<f32> = (0..n).map(|i| if i < 40 { 1.0 } else { 0.0 }).collect();
    let subject = |k: usize| -> Vec<f32> { (0..n).map(|i| if i >= n - k { 1.0 } else { 0.0 }).collect() };
    let areas = areas_with_subject(&sky, Some(&subject(20)));
    let names: Vec<AreaName> = areas.iter().map(|a| a.name).collect();
    assert_eq!(names, vec![AreaName::Subject, AreaName::Sky, AreaName::Ground]);
    for i in 0..n {
        let sum: f32 = areas.iter().map(|a| a.weight[i]).sum();
        assert!((sum - 1.0).abs() < 1e-6, "pixel {i} sums to {sum}");
    }
    assert_eq!(areas_with_subject(&sky, Some(&subject(3))), areas_of(&sky), "a sliver is not an area");
    assert_eq!(areas_with_subject(&sky, Some(&vec![1.0; n])), areas_of(&sky), "the whole frame is not a subject");
    // The canyon's live reading: a "subject" of 0.79 of the frame is the
    // scene. Half the frame is the ceiling; just under it is still a subject.
    assert_eq!(areas_with_subject(&sky, Some(&subject(79))), areas_of(&sky), "past half the frame is the scene");
    assert_eq!(areas_with_subject(&sky, Some(&subject(50)))[0].name, AreaName::Sky, "exactly half is the scene too");
    assert_eq!(areas_with_subject(&sky, Some(&subject(45)))[0].name, AreaName::Subject, "under half is a subject");
    assert_eq!(areas_with_subject(&sky, None), areas_of(&sky));
    let no_sky = vec![0.0; n];
    let names: Vec<AreaName> = areas_with_subject(&no_sky, Some(&subject(20))).iter().map(|a| a.name).collect();
    assert_eq!(names, vec![AreaName::Subject, AreaName::Background], "no sky: subject and background");
    assert_eq!(AreaName::Subject.as_str(), "subject");
}

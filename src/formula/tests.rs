//! The formula language against direct computations on small frames.

use super::*;

/// A small frame of known encoded values: a ramp across, another down.
fn frame(w: usize, h: usize) -> Vec<[f32; 3]> {
    (0..w * h).map(|i| {
        let (x, y) = ((i % w) as f32 / w as f32, (i / w) as f32 / h as f32);
        [0.1 + 0.8 * x, 0.2 + 0.6 * y, 0.5 * (x + y)]
    }).collect()
}

fn ones(n: usize) -> Vec<f32> {
    vec![1.0; n]
}

fn run(script: &str, w: usize, h: usize) -> Applied {
    let c = check(script, &[]).unwrap_or_else(|r| panic!("{script}: {r}"));
    apply(&c, &frame(w, h), w, h, &ones(w * h), &[]).expect("runs")
}

fn lin(v: f32) -> f32 {
    crate::render::srgb_to_linear(v)
}

fn enc(v: f32) -> f32 {
    crate::render::linear_to_srgb(v)
}

/// Every bad script is refused with its own reason, naming its line; every
/// good one passes with its types. Catches: a refusal folded into another,
/// the wrong line named, or a bad script let through.
#[test]
fn the_check_refuses_each_bad_script_with_its_own_reason() {
    let p = [ParamSpec { name: "k", lo: 0.0, hi: 2.0, default: 1.0 }];
    let bad: &[(&str, &str)] = &[
        ("out = src +", "line 1: the expression ends too early"),
        ("out = src $ 2", "line 1: \"$\" is not part of the language"),
        ("src", "line 1: a line is \"name = expression\""),
        ("out = foo", "line 1: \"foo\" is not a name the script has"),
        ("out = fog(src)", "line 1: \"fog\" is not a function of the language"),
        ("a = c\nc = src\nout = a", "line 1: \"c\" is used before it is assigned"),
        ("out = pow(src)", "line 1: pow takes 2 argument(s), not 1"),
        ("out = rgb(luma(src), 1)", "line 1: rgb takes 3 argument(s), not 2"),
        ("out = luma(r)", "line 1: the argument of luma must be an image, not a plane"),
        ("out = rgb(src, r, g)", "line 1: each argument of rgb must be a number or a plane, not an image"),
        ("x = 1\nout = src", "line 1: \"x\" is given to the script and cannot be assigned to"),
        ("k = 1\nout = src", "line 1: \"k\" is given to the script and cannot be assigned to"),
        ("a = src", "line 1: the script never assigns out"),
        ("out = src\na = 1", "line 2: the last line must assign out"),
        ("out = luma(src)", "line 1: out must be an image, not a plane"),
        ("out = blur(src, mean(r))", "line 1: the radius of blur must be written with numbers and parameters only"),
        ("out = blur(src, 0)", "line 1: the radius of blur is 0, outside (0, 500] thousandths of the long edge"),
        ("out = blur(src, 600 * k)", "line 1: the radius of blur is 600, outside (0, 500] thousandths of the long edge"),
        ("out = streak(src, 0, 501)", "line 1: the length of streak is 501, outside (0, 500] thousandths of the long edge"),
        ("out = streak(src, 1 / 0, 5)", "line 1: the degrees of streak is inf, not a finite number"),
        ("out = streak(1, 0, 5) + src", "line 1: what streak drags must be a plane or an image, not a number"),
        ("out = rays(src, 4, 0, 0.5)", "line 1: the across of rays is 4, outside -2..3"),
        ("out = rays(src, 0, 0, 1)", "line 1: the reach of rays is 1, outside 0.01..0.98"),
        ("out = rays(src, x, 0, 0.5)", "line 1: the numbers of rays must be written with numbers and parameters only"),
        ("out = curve(src, 0, 0, 0, 1)", "line 1: a point of curve is 0, not above the x before it"),
        ("out = curve(src, 0, 0, 1 / 0, 1)", "line 1: a point of curve is inf, not a finite number"),
        ("out = curve(src, 0, 0)", "line 1: curve takes a value and 2 to 16 points (5 to 33 arguments, an odd number), not 3"),
        ("out = src + percentile(r, 101)", "line 1: the p of percentile is 101, outside 0..100"),
        ("out = src + noise(1.5)", "line 1: the seed of noise must be a whole number from 0, written in the script"),
        ("out = src + noise(k)", "line 1: the seed of noise must be a whole number from 0, written in the script"),
        ("out = (src < 1 < 2) * src", "line 1: comparisons do not chain: put one in parentheses"),
    ];
    for (script, want) in bad {
        let got = check(script, &p).expect_err(script).to_string();
        assert_eq!(&got, want, "{script}");
    }
    let long = format!("out = src{}", " + 0".repeat(SCRIPT_MAX_BYTES / 4));
    assert!(check(&long, &[]).unwrap_err().to_string().starts_with("the script: the script is "));
    let many: String = (0..STATEMENTS_MAX).map(|i| format!("a{i} = 1\n")).collect::<String>() + "out = src";
    assert_eq!(check(&many, &[]).unwrap_err().to_string(), format!("the script: the script has {} statements, more than {STATEMENTS_MAX}", STATEMENTS_MAX + 1));
    let good = check("# a soft glow\nhalo = blur(src, 20 * k)  # wide\nout = mix(src, max(src, halo), 0.5 * area)", &p).expect("a good script");
    assert_eq!(good.types, [("halo".to_string(), Ty::Image), ("out".to_string(), Ty::Image)]);
}

/// Each function, run on a small frame, equals its direct computation at a
/// few pixels. Catches: a function wired to the wrong primitive or with its
/// arguments swapped.
#[test]
fn every_function_matches_its_direct_computation() {
    let (w, h) = (8, 6);
    let f = frame(w, h);
    let at = |script: &str, i: usize| run(script, w, h).px[i];
    let close = |a: f32, b: f32| (a - b).abs() < 2e-5;
    let lr = |i: usize| lin(f[i][0]);
    let lg = |i: usize| lin(f[i][1]);
    let lb = |i: usize| lin(f[i][2]);
    for i in [0, 13, 47] {
        // Element-wise, on the red plane, written back to all channels.
        for (script, want) in [
            ("v = abs(r - 0.3)", (lr(i) - 0.3).abs()),
            ("v = sqrt(r)", lr(i).sqrt()),
            ("v = exp(r) - 1", lr(i).exp() - 1.0),
            ("v = log(1 + r)", (1.0 + lr(i)).ln()),
            ("v = sin(r)", lr(i).sin()),
            ("v = cos(r) - 0.5", lr(i).cos() - 0.5),
            ("v = enc(r)", enc(lr(i))),
            ("v = lin(r)", lin(lr(i))),
            ("v = pow(r, 2)", lr(i).powf(2.0)),
            ("v = min(r, g)", lr(i).min(lg(i))),
            ("v = max(r, g)", lr(i).max(lg(i))),
            ("v = atan2(r, g) / 2", lr(i).atan2(lg(i)) / 2.0),
            ("v = clamp(r, 0.2, 0.4)", lr(i).clamp(0.2, 0.4)),
            ("v = mix(r, g, 0.25)", lr(i) + (lg(i) - lr(i)) * 0.25),
            ("v = smoothstep(0, 1, r)", lr(i) * lr(i) * (3.0 - 2.0 * lr(i))),
            ("v = where(r > g, r, g)", if lr(i) > lg(i) { lr(i) } else { lg(i) }),
            ("v = luma(src)", crate::pair::rec709_luma([lr(i), lg(i), lb(i)])),
            ("v = green(src)", lg(i)),
            ("v = curve(r, 0, 0.1, 1, 0.9)", 0.1 + 0.8 * lr(i)),
            ("v = mean(r) + 0 * r", (0..w * h).map(|k| f64::from(lin(f[k][0]))).sum::<f64>() as f32 / (w * h) as f32),
            ("v = (r <= g) + 0 * r", if lr(i) <= lg(i) { 1.0 } else { 0.0 }),
        ] {
            let got = at(&format!("{script}\nout = rgb(v, v, v)"), i);
            let want = enc(want.clamp(0.0, 1.0));
            assert!(close(got[0], want) && close(got[2], want), "{script} at {i}: {} vs {want}", got[0]);
        }
        let ok = crate::render::linear_to_oklab([lr(i), lg(i), lb(i)]);
        let back = crate::render::oklab_to_linear(ok);
        let got = at("out = from_oklab(oklab(src))", i);
        assert!((0..3).all(|c| close(got[c], enc(back[c].clamp(0.0, 1.0)))), "oklab round trip at {i}");
        let got = at("o = oklab(src)\nout = rgb(red(o), 0, 0)", i);
        assert!(close(got[0], enc(ok[0].clamp(0.0, 1.0))), "oklab L at {i}");
    }
    // The blur is blur_plane at the radius in thousandths of the long edge.
    let px = ((100.0f64 / 1000.0) * 8.0).round() as usize;
    let want = crate::render::blur_plane(&f.iter().map(|p| lin(p[0])).collect::<Vec<_>>(), w, h, px);
    let got = run("v = blur(r, 100)\nout = rgb(v, v, v)", w, h).px;
    assert!((0..w * h).all(|i| close(got[i][0], enc(want[i].clamp(0.0, 1.0)))), "blur");
    // The noise is the hashed generator's, pixel by pixel.
    let got = run("v = 0.5 + 0.1 * noise(7)\nout = rgb(v, v, v)", w, h).px;
    assert!((0..w * h).all(|i| close(got[i][0], enc((0.5 + 0.1 * crate::pair::align::img::gauss(7, i as u64)).clamp(0.0, 1.0)))), "noise");
    // The percentile of the red plane.
    let mut reds: Vec<f32> = f.iter().map(|p| lin(p[0])).collect();
    reds.sort_unstable_by(f32::total_cmp);
    let p50 = reds[((0.5 * (reds.len() - 1) as f64).round()) as usize];
    let got = at("v = percentile(r, 50) + 0 * r\nout = rgb(v, v, v)", 0);
    assert!(close(got[0], enc(p50)), "percentile");
    // x and y, across and down.
    let got = at("out = rgb(x, y, 0)", 9);
    assert!(close(got[0], enc(1.5 / 8.0)) && close(got[1], enc(1.5 / 6.0)), "x and y");
}

/// A number goes with a plane and an image, a plane with an image to each
/// channel. Catches: a plane added to only one channel.
#[test]
fn values_broadcast_number_plane_image() {
    let (w, h) = (4, 3);
    let f = frame(w, h);
    let got = run("out = src * 0 + r", w, h).px;
    for (i, p) in got.iter().enumerate() {
        let want = enc(lin(f[i][0]));
        assert!(p.iter().all(|c| (c - want).abs() < 2e-5), "the plane on every channel at {i}");
    }
    let c = check("out = src + 0.1", &[]).unwrap();
    assert_eq!(c.types, [("out".to_string(), Ty::Image)]);
    let c = check("a = r * 2\nk3 = 3 * 4\nout = src - a", &[]).unwrap();
    assert_eq!(c.types.iter().map(|t| t.1).collect::<Vec<_>>(), [Ty::Plane, Ty::Num, Ty::Image]);
}

/// `out = src` gives the master back bit for bit (a value the script leaves
/// as it came is not sent through the transfer again); outside the area the
/// source is kept bit for bit; a pixel where `out` is not finite keeps the
/// source and is counted. Catches: a transfer that drifts (a module that
/// changes nothing would count as changing pixels), a blend that touches
/// pixels outside the area, or NaN written out.
#[test]
fn the_source_comes_back_and_the_area_and_non_finite_pixels_keep_it() {
    let (w, h) = (16, 8);
    let f = frame(w, h);
    assert_eq!(run("out = src", w, h).px, f, "out = src is the source bit for bit");
    let c = check("out = src * 0.5", &[]).unwrap();
    let area: Vec<f32> = (0..w * h).map(|i| if i % w < w / 2 { 0.0 } else { 1.0 }).collect();
    let got = apply(&c, &f, w, h, &area, &[]).unwrap();
    for i in 0..w * h {
        if area[i] == 0.0 {
            assert_eq!(got.px[i].map(f32::to_bits), f[i].map(f32::to_bits), "outside the area at {i}");
        } else {
            assert_ne!(got.px[i], f[i]);
        }
    }
    let c = check("out = src / (x - x)", &[]).unwrap();
    let got = apply(&c, &f, w, h, &ones(w * h), &[]).unwrap();
    assert_eq!(got.nonfinite, w * h);
    assert_eq!(got.px, f, "every pixel keeps the source");
}

/// The evaluator never holds more planes than the check estimates, for a
/// set of scripts, and frees what it no longer needs (a long script holds
/// far fewer planes than it assigns). Catches: a value kept past its last
/// use, or an estimate that misses the blur's scratch.
#[test]
fn the_planes_held_stay_within_the_estimate() {
    let (w, h) = (12, 9);
    for script in [
        "out = src",
        "out = src * 0.5 + 0.1",
        "a = blur(src, 50)\nout = mix(src, a, area)",
        "l = luma(src)\nm = smoothstep(0.2, 0.8, blur(l, 30))\nout = src * (1 + 0.2 * m)",
        "o = oklab(src)\nout = from_oklab(rgb(red(o), green(o) * 1.2, blue(o) * 1.2))",
        "a1 = r\na2 = a1 * 2\na3 = a2 * 2\na4 = a3 * 2\na5 = a4 * 2\nout = rgb(a5, g, a2 * 0)",
        "out = streak(src, 45, 100) + rays(src, 0.5, 0, 0.9)",
        "out = src + rays(luma(src), 0.5, 0, 0.9) + streak(r, 0, 50)",
        "p = percentile(src, 99)\nout = clamp(src / p, 0, 1) + 0.01 * noise(3)",
    ] {
        let c = check(script, &[]).unwrap();
        let got = apply(&c, &frame(w, h), w, h, &ones(w * h), &[]).unwrap();
        assert!(got.planes_held <= c.peak_planes, "{script}: held {} > estimated {}", got.planes_held, c.peak_planes);
        assert!(got.planes_held > 0, "{script}: the meter counts");
    }
    let c = check("a1 = r\na2 = a1 * 2\na3 = a2 * 2\na4 = a3 * 2\na5 = a4 * 2\nout = rgb(a5, g, a2 * 0)", &[]).unwrap();
    assert!(c.peak_planes < 9, "values are freed at their last use: {}", c.peak_planes);
}

/// The same bytes on one thread and on many. Catches: a whole-frame number
/// summed in thread order.
#[test]
fn the_result_does_not_depend_on_the_thread_count() {
    let (w, h) = (64, 48);
    let script = "m = mean(src)\nbl = blur(luma(src), 40)\nout = src * (1 + bl - m) + 0.02 * noise(11)";
    let c = check(script, &[]).unwrap();
    let f = frame(w, h);
    let many = apply(&c, &f, w, h, &ones(w * h), &[]).unwrap().px;
    let pool = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap();
    let one = pool.install(|| apply(&c, &f, w, h, &ones(w * h), &[]).unwrap().px);
    let again = apply(&c, &f, w, h, &ones(w * h), &[]).unwrap().px;
    assert!(many.iter().zip(&one).all(|(a, b)| a.map(f32::to_bits) == b.map(f32::to_bits)), "one thread and many");
    assert_eq!(many, again, "two runs");
}

/// A blur in thousandths of the long edge means the same at full size and
/// at half size: the full-size result, halved, is closer to the half-size
/// run at the SAME radius than to one at twice the radius. The two
/// distances are printed. Catches: a radius in pixels.
#[test]
fn a_blur_means_the_same_at_full_and_half_size() {
    let (w, h) = (128, 96);
    let full: Vec<[f32; 3]> = (0..w * h).map(|i| {
        let (x, y) = (i % w, i / w);
        let v = if (x / 8 + y / 8) % 2 == 0 { 0.9 } else { 0.1 };
        [v, v, v]
    }).collect();
    let half: Vec<[f32; 3]> = (0..(w / 2) * (h / 2)).map(|i| {
        let (x, y) = (2 * (i % (w / 2)), 2 * (i / (w / 2)));
        let avg = |c: usize| (full[y * w + x][c] + full[y * w + x + 1][c] + full[(y + 1) * w + x][c] + full[(y + 1) * w + x + 1][c]) / 4.0;
        [avg(0), avg(1), avg(2)]
    }).collect();
    let go = |script: &str, f: &[[f32; 3]], w: usize, h: usize| apply(&check(script, &[]).unwrap(), f, w, h, &ones(w * h), &[]).unwrap().px;
    let big = go("out = blur(src, 60)", &full, w, h);
    let down: Vec<f32> = (0..(w / 2) * (h / 2)).map(|i| {
        let (x, y) = (2 * (i % (w / 2)), 2 * (i / (w / 2)));
        (big[y * w + x][0] + big[y * w + x + 1][0] + big[(y + 1) * w + x][0] + big[(y + 1) * w + x + 1][0]) / 4.0
    }).collect();
    let dist = |p: &[[f32; 3]]| down.iter().zip(p).map(|(a, b)| f64::from((a - b[0]).abs())).sum::<f64>() / down.len() as f64;
    let same = dist(&go("out = blur(src, 60)", &half, w / 2, h / 2));
    let twice = dist(&go("out = blur(src, 120)", &half, w / 2, h / 2));
    println!("mean |full halved − half| at the same radius {same:.5}, at twice the radius {twice:.5}");
    assert!(same < twice, "{same} vs {twice}");
}

/// Light is dragged where the words say: a streak runs along its angle and
/// not across it; rays run away from their point only, and a dark bar in the
/// way leaves a shadow behind it; a flat plane stays flat. Catches: an angle
/// turned the wrong way, rays drawn towards the point, a weight that does not
/// sum to 1.
#[test]
fn light_is_dragged_along_its_path_and_a_dark_thing_shades_it() {
    let (w, h) = (101usize, 101usize);
    let dot: Vec<f32> = (0..w * h).map(|i| if (i % w).abs_diff(50) <= 1 && (i / w).abs_diff(50) <= 1 { 1.0 } else { 0.0 }).collect();
    let at = |p: &[f32], x: usize, y: usize| p[y * w + x];
    let s = super::smear::streak(&dot, w, h, 0.0, 30.0);
    assert!(at(&s, 65, 50) > 0.0 && at(&s, 35, 50) > 0.0 && at(&s, 50, 65) == 0.0, "across");
    assert!((at(&s, 65, 50) - at(&s, 35, 50)).abs() < 1e-4, "both ways alike");
    let s = super::smear::streak(&dot, w, h, 45.0, 40.0);
    assert!(at(&s, 60, 40) > 0.0 && at(&s, 60, 60) == 0.0, "45 degrees goes up to the right");
    let r = super::smear::rays(&dot, w, h, 0.5, 0.0, 0.9);
    assert!(at(&r, 50, 80) > 0.0 && at(&r, 50, 30) == 0.0, "away from the point");
    // A lit band at the top, a dark bar under its middle.
    let lit: Vec<f32> = (0..w * h).map(|i| if i / w < 40 && !(i / w >= 20 && (i % w).abs_diff(50) < 8) { 1.0 } else { 0.0 }).collect();
    let r = super::smear::rays(&lit, w, h, 0.5, -0.5, 0.9);
    assert!(at(&r, 50, 70) < 0.8 * at(&r, 80, 70), "shade behind the bar: {} vs {}", at(&r, 50, 70), at(&r, 80, 70));
    let flat = vec![0.3f32; w * h];
    for p in [super::smear::streak(&flat, w, h, 20.0, 30.0), super::smear::rays(&flat, w, h, 0.2, -1.0, 0.98)] {
        assert!(p.iter().all(|v| (v - 0.3).abs() < 1e-4), "flat stays flat");
    }
}

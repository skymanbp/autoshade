// One pass over the per-pixel stages of the CPU fit preview.
const ABSENT: u32 = 0xffffffffu;

struct Recipe {
    tone: u32, red: u32, green: u32, blue: u32,
    wb: u32, mixer: u32, grade: u32,
    saturation: f32, vibrance: f32,
    vignette: u32, width: u32,
}

// Three consecutive f32s per pixel, as in Rust's [f32; 3]. A storage array of
// vec3<f32> would instead pad every element to four f32s.
@group(0) @binding(0) var<storage, read> source_pixels: array<f32>;
@group(0) @binding(1) var<storage, read> recipe: Recipe;
@group(0) @binding(2) var<storage, read> luts: array<f32>;
@group(0) @binding(3) var<storage, read_write> output_pixels: array<u32>;

fn luma(pixel: vec3<f32>) -> f32 {
    return 0.299 * pixel.r + 0.587 * pixel.g + 0.114 * pixel.b;
}

fn sample_curve(offset: u32, last: u32, value: f32) -> f32 {
    if offset == ABSENT {
        return value;
    }
    let position = clamp(value, 0.0, 1.0) * f32(last);
    let index = u32(position);
    if index >= last {
        return luts[offset + last];
    }
    let weight = position - f32(index);
    return luts[offset + index] * (1.0 - weight) + luts[offset + index + 1u] * weight;
}

fn rgb(h: f32, s: f32, l: f32) -> vec3<f32> {
    if s < 1e-6 { return vec3<f32>(l); }
    let q = select(l + s - l * s, l * (1.0 + s), l < 0.5);
    let p = 2.0 * l - q;
    let t = fract(vec3<f32>(h) + vec3<f32>(1.0 / 3.0, 0.0, -1.0 / 3.0));
    let ramp = saturate(min(t, vec3<f32>(2.0 / 3.0) - t) * 6.0);
    return vec3<f32>(p) + (q - p) * ramp;
}

fn triple(i: u32) -> vec3<f32> {
    return vec3<f32>(luts[i], luts[i + 1u], luts[i + 2u]);
}

fn mix_bands(c: vec3<f32>, base: u32) -> vec3<f32> {
    let hi = max(max(c.r, c.g), c.b);
    let lo = min(min(c.r, c.g), c.b);
    let d = hi - lo;
    if d <= 0.05 { return c; }
    let l = (hi + lo) * 0.5;
    let s = d / select(hi + lo, 2.0 - hi - lo, l > 0.5);
    var sector = (c.r - c.g) / d + 4.0;
    if hi == c.r { sector = (c.g - c.b) / d; }
    else if hi == c.g { sector = (c.b - c.r) / d + 2.0; }
    let h = fract(sector / 6.0);
    let degrees = h * 360.0;
    var a = base;
    while a < base + 28u && degrees >= luts[a + 4u] { a += 4u; }
    let b = select(a + 4u, base, a == base + 28u);
    let end = select(luts[b], 360.0, b == base);
    let weight = (degrees - luts[a]) / (end - luts[a]);
    let shift = mix(triple(a + 1u), triple(b + 1u), weight) * smoothstep(0.05, 0.22, d);
    return rgb(fract(h + shift.x / 1200.0), saturate(s * (1.0 + shift.y / 100.0)), saturate(l * (1.0 + shift.z / 200.0)));
}

// Weights use the original luma. Each wheel tints at the current luma.
fn grade_weights(base: u32, l: f32) -> vec4<f32> {
    let mid = 0.5 - 0.25 * (luts[base] / 100.0);
    let blend = luts[base + 1u] / 100.0;
    let sh = 1.0 - smoothstep(mid - max(mid * blend, 0.02), mid, l);
    let hi = smoothstep(mid, mid + max((1.0 - mid) * blend, 0.02), l);
    return vec4<f32>(sh, saturate(1.0 - hi - sh), hi, 1.0);
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= arrayLength(&output_pixels) {
        return;
    }
    let offset = id.x * 3u;
    var pixel = vec3<f32>(source_pixels[offset], source_pixels[offset + 1u], source_pixels[offset + 2u]);
    var boundary = false;
    if recipe.wb != ABSENT {
        pixel = vec3<f32>(
            sample_curve(recipe.wb, 4095u, pixel.r),
            sample_curve(recipe.wb + 4096u, 4095u, pixel.g),
            sample_curve(recipe.wb + 8192u, 4095u, pixel.b),
        );
    }
    if recipe.vignette != ABSENT {
        // As in develop::radial_gain, apply the gain in linear light after WB.
        let size = vec2<u32>(recipe.width, arrayLength(&output_pixels) / recipe.width);
        let center = vec2<f32>(size - vec2<u32>(1u)) * 0.5;
        let xy = vec2<u32>(id.x % recipe.width, id.x / recipe.width);
        let radius = length(vec2<f32>(xy) - center) / max(length(center), 1.0);
        let gain = sample_curve(recipe.vignette, 4095u, radius);
        let change = abs(gain - 1.0);
        boundary = abs(change - 1e-6) < 5e-7;
        if change >= 1e-6 {
            for (var i = 0u; i < 3u; i++) {
                let linear = sample_curve(recipe.vignette + 4096u, 4095u, pixel[i]);
                pixel[i] = sample_curve(recipe.vignette + 8192u, 4095u, linear * gain);
            }
        }
    }
    if recipe.tone != ABSENT {
        let previous = luma(pixel);
        boundary = boundary || abs(previous - 0.0001) <= 1e-8;
        let next = sample_curve(recipe.tone, 4095u, previous);
        if previous > 0.0001 {
            pixel = clamp(pixel * (next / previous), vec3<f32>(0.0), vec3<f32>(1.0));
        } else {
            pixel = vec3<f32>(next);
        }
    }
    pixel = vec3<f32>(
        sample_curve(recipe.red, 255u, pixel.r),
        sample_curve(recipe.green, 255u, pixel.g),
        sample_curve(recipe.blue, 255u, pixel.b),
    );
    if recipe.mixer != ABSENT {
        if any(pixel != saturate(pixel)) {
            output_pixels[id.x] = 0xff000000u;
            return;
        }
        pixel = mix_bands(pixel, recipe.mixer);
    }
    if recipe.grade != ABSENT {
        let weights = grade_weights(recipe.grade, luma(pixel));
        boundary = boundary || any(abs(weights - vec4<f32>(1e-4)) < vec4<f32>(1e-5));
        for (var i = 0u; i < 4u; i++) {
            let w = weights[i];
            if w <= 1e-4 { continue; }
            let wheel = triple(recipe.grade + 2u + 3u * i);
            if wheel.y > 1e-4 {
                let tint = rgb(wheel.x / 360.0, 1.0, luma(pixel));
                pixel = saturate(pixel + (tint - pixel) * (wheel.y / 100.0 * w * 0.4));
            }
            if abs(wheel.z) > 1e-4 {
                pixel = saturate(pixel * (1.0 + wheel.z / 100.0 * w * 0.5));
            }
        }
    }
    let saturation = recipe.saturation;
    let vibrance = recipe.vibrance;
    if saturation != 0.0 || vibrance != 0.0 {
        let luminance = luma(pixel);
        let highest = max(max(pixel.r, pixel.g), pixel.b);
        let lowest = min(min(pixel.r, pixel.g), pixel.b);
        var pixel_saturation = 0.0;
        boundary = boundary || abs(highest - 0.0001) <= 1e-8;
        if highest > 0.0001 {
            pixel_saturation = (highest - lowest) / highest;
        }
        let factor = max(1.0 + saturation + vibrance * (1.0 - pixel_saturation), 0.0);
        let gray = vec3<f32>(luminance);
        pixel = clamp(gray + (pixel - gray) * factor, vec3<f32>(0.0), vec3<f32>(1.0));
    }
    // Use the spare byte to request CPU rounding near a half-step.
    let code = clamp(pixel, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0;
    boundary = boundary || any(abs(fract(code) - vec3<f32>(0.5)) < vec3<f32>(0.002));
    output_pixels[id.x] = pack4x8unorm(vec4<f32>(pixel, select(0.0, 1.0, boundary)));
}

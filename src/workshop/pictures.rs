//! The planner's PICTURES under one budget — the one rule the window and the
//! CLI session both send by: at most [`PLANNER_PICTURES_MAX`] pictures per
//! call, in this order: the canvas, the photograph as it opened, the maps of
//! this turn's measures, then the other bench photos. When every other bench
//! photo fits in what is left, each goes in alone (at
//! [`super::BENCH_PICTURE_EDGE`], as made by the caller); when they do not,
//! the photos named this turn — in the photographer's message or in a step —
//! go in alone while the budget lasts, and all the others share CONTACT
//! SHEETS: [`SHEET_TILES`] labelled tiles each (the bench letter drawn by the
//! program on every tile), the sheet [`SHEET_EDGE`] px wide.

use std::path::{Path, PathBuf};

/// The most pictures one planner call carries.
pub const PLANNER_PICTURES_MAX: usize = 8;

/// The bench photos one contact sheet holds.
pub const SHEET_TILES: usize = 12;

/// The long edge of a contact sheet, px: [`SHEET_COLUMNS`] tiles across.
pub const SHEET_EDGE: u32 = 1024;

/// A sheet is 4 tiles across and up to 3 down, so a tile is a square of
/// `SHEET_EDGE / SHEET_COLUMNS` = 256 px.
const SHEET_COLUMNS: usize = 4;
const TILE: u32 = SHEET_EDGE / SHEET_COLUMNS as u32;

/// What one planner call's pictures are made from.
pub struct Pictures<'a> {
    /// The active card's rendition, a JPEG (none while the window has no
    /// picture of it yet).
    pub canvas: Option<Vec<u8>>,
    /// The photograph as it opened, a JPEG.
    pub opened: Option<Vec<u8>>,
    /// This turn's maps, each with its caption, in the order measured.
    pub maps: &'a [(String, Vec<u8>)],
    /// The bench photos other than the canvas photo: label and file, in bench
    /// order.
    pub others: &'a [(String, PathBuf)],
    /// The labels named this turn ([`mentioned`], [`super::Step::photos`]).
    pub named: &'a [String],
}

/// The caption of a contact sheet of bench photos `labels`.
pub fn sheet_caption(labels: &[String]) -> String {
    format!("a contact sheet of bench photos {}", labels.join(", "))
}

/// The labels a photographer's message names: each run of ASCII letters and
/// digits, written in capitals, that is a bench label ("B", "C2"). Lower case
/// is left alone, so the article "a" names nothing.
pub fn mentioned(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty() && *t == t.to_ascii_uppercase() && t.starts_with(|c: char| c.is_ascii_uppercase()) && super::bench_index(t).is_some())
        .map(str::to_string)
        .collect()
}

/// How the other bench photos go in, as positions into `others`: those
/// alone, and the sheets with theirs — with `slots` pictures left after the
/// canvas, the photograph as it opened and the maps. Photos past what the
/// sheets hold are left out.
fn layout(others: &[(String, PathBuf)], named: &[String], slots: usize) -> (Vec<usize>, Vec<Vec<usize>>) {
    if others.len() <= slots {
        return ((0..others.len()).collect(), Vec::new());
    }
    let is_named = |i: &usize| named.iter().any(|n| n.eq_ignore_ascii_case(&others[*i].0));
    let named_at: Vec<usize> = (0..others.len()).filter(is_named).collect();
    // As many named photos alone as leave room for the sheets the rest need.
    let sheets = |rest: usize| rest.div_ceil(SHEET_TILES);
    let mut alone = named_at.len();
    while alone > 0 && alone + sheets(others.len() - alone) > slots {
        alone -= 1;
    }
    let singles: Vec<usize> = named_at[..alone].to_vec();
    let rest: Vec<usize> = (0..others.len()).filter(|i| !singles.contains(i)).collect();
    let room = slots.saturating_sub(singles.len()) * SHEET_TILES;
    let sheeted: Vec<Vec<usize>> = rest[..rest.len().min(room)].chunks(SHEET_TILES).map(<[usize]>::to_vec).collect();
    (singles, sheeted)
}

/// One call's pictures, and the bench photos that went without one.
#[derive(Debug, Default)]
pub struct Budgeted {
    /// Each picture with its caption, in the order sent.
    pub pictures: Vec<(String, Vec<u8>)>,
    /// The labels of the other bench photos no picture shows (it could not
    /// be made, or the sheets were full), which the planner is told.
    pub unpictured: Vec<String>,
}

/// One call's pictures, each with its caption ([`super::caption`]), under the
/// budget. `picture` makes a bench photo's picture (a JPEG); a photo whose
/// picture cannot be made goes in without one, and is among the
/// [`Budgeted::unpictured`] the request names. Maps past the budget are left
/// out, the newest kept.
pub fn budget(p: Pictures<'_>, mut picture: impl FnMut(&Path) -> anyhow::Result<Vec<u8>>) -> Budgeted {
    use super::caption;
    let mut out: Vec<(String, Vec<u8>)> = p.canvas.map(|j| (caption::CANVAS.to_string(), j)).into_iter().collect();
    out.extend(p.opened.map(|j| (caption::OPENED.to_string(), j)));
    let room = PLANNER_PICTURES_MAX.saturating_sub(out.len());
    out.extend(p.maps[p.maps.len().saturating_sub(room)..].iter().cloned());
    let (singles, sheets) = layout(p.others, p.named, PLANNER_PICTURES_MAX.saturating_sub(out.len()));
    let mut shown: Vec<String> = Vec::new();
    for i in singles {
        let (label, path) = &p.others[i];
        if let Ok(j) = picture(path) {
            out.push((caption::bench(label), j));
            shown.push(label.clone());
        }
    }
    for sheet in sheets {
        let tiles: Vec<(String, image::DynamicImage)> = sheet
            .iter()
            .filter_map(|&i| {
                let (label, path) = &p.others[i];
                let img = picture(path).ok().and_then(|j| image::load_from_memory(&j).ok())?;
                Some((label.clone(), img))
            })
            .collect();
        if tiles.is_empty() {
            continue;
        }
        if let Ok(j) = contact_sheet(&tiles) {
            let labels: Vec<String> = tiles.into_iter().map(|(l, _)| l).collect();
            out.push((sheet_caption(&labels), j));
            shown.extend(labels);
        }
    }
    let unpictured = p.others.iter().map(|(l, _)| l.clone()).filter(|l| !shown.contains(l)).collect();
    Budgeted { pictures: out, unpictured }
}

/// A contact sheet of `tiles` (at most [`SHEET_TILES`]), a JPEG: each photo
/// fitted into its 256 px square on a dark ground, its label drawn in white
/// on black at the square's top left.
pub fn contact_sheet(tiles: &[(String, image::DynamicImage)]) -> anyhow::Result<Vec<u8>> {
    let rows = tiles.len().div_ceil(SHEET_COLUMNS).max(1) as u32;
    let mut sheet = image::RgbImage::from_pixel(SHEET_EDGE, rows * TILE, image::Rgb([24, 24, 26]));
    for (k, (label, img)) in tiles.iter().take(SHEET_TILES).enumerate() {
        let (cx, cy) = ((k % SHEET_COLUMNS) as u32 * TILE, (k / SHEET_COLUMNS) as u32 * TILE);
        let fit = crate::render::thumbnail(img, TILE - 4, TILE - 4).to_rgb8();
        let (ox, oy) = (cx + (TILE - fit.width()) / 2, cy + (TILE - fit.height()) / 2);
        image::imageops::replace(&mut sheet, &fit, i64::from(ox), i64::from(oy));
        draw_label(&mut sheet, cx + 4, cy + 4, label);
    }
    let mut out = Vec::new();
    image::DynamicImage::ImageRgb8(sheet).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Jpeg)?;
    Ok(out)
}

/// The size of one glyph pixel on a tile: a label 7 glyph pixels high stands
/// 28 px, an eighth of a tile.
pub const GLYPH_SCALE: u32 = TILE / 64;

/// The pad around a label inside its black box, px.
const LABEL_PAD: u32 = GLYPH_SCALE;

/// `label` in white on a black box, its top left at (`x`, `y`).
fn draw_label(img: &mut image::RgbImage, x: u32, y: u32, label: &str) {
    let glyphs: Vec<[u8; 7]> = label.chars().filter_map(glyph).collect();
    let (w, h) = (glyphs.len() as u32 * 6 * GLYPH_SCALE + LABEL_PAD, 7 * GLYPH_SCALE + 2 * LABEL_PAD);
    for py in y..(y + h).min(img.height()) {
        for px in x..(x + w + LABEL_PAD).min(img.width()) {
            img.put_pixel(px, py, image::Rgb([0, 0, 0]));
        }
    }
    for (g, rows) in glyphs.iter().enumerate() {
        for (r, bits) in rows.iter().enumerate() {
            for c in 0..5u32 {
                if bits & (0b10000 >> c) == 0 {
                    continue;
                }
                let (gx, gy) = (x + LABEL_PAD + (g as u32 * 6 + c) * GLYPH_SCALE, y + LABEL_PAD + r as u32 * GLYPH_SCALE);
                for py in gy..(gy + GLYPH_SCALE).min(img.height()) {
                    for px in gx..(gx + GLYPH_SCALE).min(img.width()) {
                        img.put_pixel(px, py, image::Rgb([255, 255, 255]));
                    }
                }
            }
        }
    }
}

/// The 5 x 7 glyph of a bench label's character (A–Z, 0–9), one row a byte,
/// the leftmost column the highest of five bits.
pub fn glyph(c: char) -> Option<[u8; 7]> {
    Some(match c {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b10101, 0b01010],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111],
        '3' => [0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
        _ => return None,
    })
}

/// Where the centre of glyph pixel (`row`, `col`) of character `g` of a
/// label lands on a tile whose top left is (`x`, `y`) — what a test reads the
/// drawn letter back at.
pub fn glyph_centre(x: u32, y: u32, g: u32, row: u32, col: u32) -> (u32, u32) {
    (x + 4 + LABEL_PAD + (g * 6 + col) * GLYPH_SCALE + GLYPH_SCALE / 2, y + 4 + LABEL_PAD + row * GLYPH_SCALE + GLYPH_SCALE / 2)
}

/// The top left of tile `k` of a sheet.
pub fn tile_origin(k: usize) -> (u32, u32) {
    ((k % SHEET_COLUMNS) as u32 * TILE, (k / SHEET_COLUMNS) as u32 * TILE)
}

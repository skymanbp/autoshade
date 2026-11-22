//! Searching the library: which finished photos have a scene AND a light like
//! this one's.

use std::path::Path;

use super::light::Light;
use super::{Entry, Library};

/// How many finished photos one develop leans on, at most.
pub const REFERENCE_COUNT: usize = 3;

/// Two entries whose image vectors are at least this similar are versions of
/// ONE shot (an export and its re-edit, a noise-reduced copy), and take one
/// reference slot between them (user ruling 2026-10-14). Measured on the
/// photographer's 94-photo album: the three version pairs read 0.985, 0.991
/// and 1.000, the closest two DIFFERENT frames (one sunset, two exposures
/// minutes apart) 0.947; the line sits in that gap.
const SAME_SHOT: f64 = 0.97;

/// The least scene similarity (image-vector cosine) a reference needs.
/// Measured on the photographer's 94-photo album: two different photos read
/// 0.618 at the median and 0.72 at the 90th percentile; the best scene of
/// a bright roadside cafe sign under a blue sky was a canyon at 0.676, while
/// a desert highway's open-landscape neighbours (daylight fields under a blue
/// sky) read 0.71–0.72. The line keeps the kin and drops "anything else in
/// the library".
pub const SCENE_FLOOR: f64 = 0.70;

/// The least light agreement ([`Light::overlap`]) a reference needs: more
/// than half of the two pictures' light the same (owner's ruling 2026-11-21 —
/// a reference that does not share the light misleads the grade, and none is
/// better). Measured on the photographer's 94-photo album: the low-sun,
/// purple-graded canyon that every one of four bright midday desert frames
/// used to get as its first reference overlaps them 0.32–0.41; the
/// golden-hour references of golden-hour photos overlap them 0.87–1.00. Leave-one-out over the album, the
/// old scene-only top three shared under half the light in 145 of 282
/// references; with both floors 73 of 94 photos keep three references, 13
/// keep one or two, and 8 get none.
pub const LIGHT_FLOOR: f64 = 0.5;

/// What a search asks with.
#[derive(Debug, Clone, Copy)]
pub struct Query<'a> {
    /// The develop's image vector.
    pub image: &'a [f32],
    /// A photo the search must not return (the one being developed, when it
    /// is itself in the library).
    pub exclude: Option<&'a Path>,
}

/// One entry a search returned, with what it scored.
#[derive(Debug, Clone, Copy)]
pub struct Hit<'a> {
    pub entry: &'a Entry,
    /// Cosine similarity of the two image vectors (1 = same frame).
    pub scene: f64,
}

/// One entry as the search weighed it, before the floors and the version
/// rule — what the offline diagnostic prints.
#[derive(Debug, Clone, Copy)]
pub struct Candidate<'a> {
    pub entry: &'a Entry,
    /// Cosine similarity of the two image vectors.
    pub scene: f64,
    /// The entry's own light ([`Light::of`] its image vector).
    pub light: Light,
    /// How far its light agrees with the query's ([`Light::overlap`]).
    pub light_overlap: f64,
}

impl Candidate<'_> {
    pub fn scene_passes(&self) -> bool {
        self.scene >= SCENE_FLOOR
    }

    pub fn light_passes(&self) -> bool {
        self.light_overlap >= LIGHT_FLOOR
    }

    /// A version of THIS frame (scene cosine with the query ≥ [`SAME_SHOT`]):
    /// the photographer's own finish of the photo being developed.
    pub fn same_frame(&self) -> bool {
        self.scene >= SAME_SHOT
    }

    /// The light floor is waived for [`same_frame`](Self::same_frame): the
    /// owner's own grade of this frame is the strongest taste evidence even
    /// when it moved the frame into another light, and it leads when it is
    /// the closest (owner's rulings 2026-10-14 and 2026-11-21). Nothing else
    /// is waived.
    pub fn light_waived(&self) -> bool {
        self.same_frame() && !self.light_passes()
    }

    /// Both floors, with [`light_waived`](Self::light_waived) applied.
    pub fn passes(&self) -> bool {
        self.scene_passes() && (self.light_passes() || self.same_frame())
    }

    /// The ranking score: scene AND light, as their product — a same-frame
    /// finish ranks by its scene alone, so it leads.
    pub fn score(&self) -> f64 {
        if self.same_frame() { self.scene } else { self.scene * self.light_overlap }
    }
}

fn cosine(a: &[f32], b: &[f32]) -> Option<f64> {
    (a.len() == b.len() && !a.is_empty()).then(|| a.iter().zip(b).map(|(&x, &y)| f64::from(x) * f64::from(y)).sum())
}

fn same_file(a: &str, b: &Path) -> bool {
    let b = std::path::absolute(b).unwrap_or_else(|_| b.to_path_buf()).display().to_string();
    if cfg!(windows) { a.eq_ignore_ascii_case(&b) } else { a == b }
}

impl Library {
    /// The query's light, and every entry weighed against `q`, best
    /// [`Candidate::score`] first (ties keep library order).
    pub fn candidates<'a>(&'a self, q: &Query<'_>) -> (Light, Vec<Candidate<'a>>) {
        self.candidates_by(q, &Light::of)
    }

    pub(super) fn candidates_by<'a>(&'a self, q: &Query<'_>, light_of: &dyn Fn(&[f32]) -> Light) -> (Light, Vec<Candidate<'a>>) {
        let mine = light_of(q.image);
        let mut out: Vec<Candidate<'a>> = self
            .entries
            .iter()
            .filter(|e| q.exclude.is_none_or(|x| !same_file(&e.path, x)))
            .filter_map(|e| {
                let light = light_of(&e.image);
                Some(Candidate { entry: e, scene: cosine(q.image, &e.image)?, light, light_overlap: mine.overlap(&light) })
            })
            .collect();
        out.sort_by(|a, b| b.score().total_cmp(&a.score()));
        (mine, out)
    }

    /// Up to `k` entries whose scene AND light are like `q`'s, best first.
    ///
    /// An entry under either floor ([`SCENE_FLOOR`], [`LIGHT_FLOOR`]) is never
    /// returned, so a search may return fewer than `k`, or none — and none is
    /// the answer when no finished photo shares this photo's light, rather
    /// than the closest scene in the wrong light (owner's ruling 2026-11-21).
    /// Only the photo is asked: a develop guided by a typed direction does
    /// not search the library at all (user ruling 2026-10-14). Ties keep
    /// library order, so a search is deterministic. Versions of one shot
    /// ([`SAME_SHOT`]) count once: the best-ranked stands for them and the
    /// next different photo takes the freed slot. The develop's own finished
    /// version is NOT dropped by this — it is compared with the other
    /// references, not with the query, so it leads when it is the closest
    /// (user ruling 2026-10-14) — and the light floor is waived for it
    /// ([`Candidate::light_waived`]), however its grade moved the light.
    pub fn search<'a>(&'a self, q: &Query<'_>, k: usize) -> Vec<Hit<'a>> {
        self.search_by(q, k, &Light::of)
    }

    /// [`search`](Self::search) with the light measure passed in — the seam
    /// tests set each entry's light through.
    pub(super) fn search_by<'a>(&'a self, q: &Query<'_>, k: usize, light_of: &dyn Fn(&[f32]) -> Light) -> Vec<Hit<'a>> {
        let mut kept: Vec<Hit<'a>> = Vec::with_capacity(k);
        for c in self.candidates_by(q, light_of).1 {
            if kept.len() == k {
                break;
            }
            if !c.passes() {
                continue;
            }
            let another_version =
                kept.iter().any(|t| cosine(&t.entry.image, &c.entry.image).is_some_and(|s| s >= SAME_SHOT));
            if !another_version {
                kept.push(Hit { entry: c.entry, scene: c.scene });
            }
        }
        kept
    }
}

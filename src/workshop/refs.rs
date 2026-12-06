//! The REFERENCE PHOTOS a step names in `refs` (an `adjust`, a `fill`, a
//! `reimagine`): the refusal of the names themselves, the picture of a bench
//! photo as the photographer knows it, and what both runners — the headless
//! session and the window — hand the library: the AI edit's named references
//! (`pipeline::edit::named`) and the image model's reference picture
//! (`generative::reference`). A label is resolved to its file by the runner;
//! no file name reaches a model request.

use std::path::{Path, PathBuf};

use anyhow::{anyhow, Result};

use crate::config::Config;
use crate::generative::reference::Reference;
use crate::pipeline::edit::named::NamedReference;
use crate::recipe::EditRecipe;

/// Why a step's `refs` cannot be run as written, before the bench is read:
/// more than `max`, a label that cannot be one, one photo named twice.
pub(super) fn refusal(step: &str, refs: &[String], max: usize) -> Option<String> {
    let step = if step.starts_with(['a', 'e', 'i', 'o', 'u']) { format!("an {step}") } else { format!("a {step}") };
    if refs.len() > max {
        let most = if max == 1 { "one reference photo".to_string() } else { format!("{max} reference photos") };
        return Some(format!("{step} may name at most {most} in refs"));
    }
    if refs.iter().any(|r| r.trim().is_empty() || r.len() > 64) {
        return Some("a reference photo's label is not a bench label".into());
    }
    let up: Vec<String> = refs.iter().map(|r| r.trim().to_uppercase()).collect();
    (1..up.len()).any(|i| up[..i].contains(&up[i])).then(|| format!("{step} names the same reference photo twice"))
}

/// A develop the window holds for a bench photo and has not saved: the file
/// its pixels come from (the photo, or its active card's master) and the
/// recipe.
#[derive(Debug, Clone)]
pub struct Held {
    pub source: PathBuf,
    pub recipe: EditRecipe,
}

/// One reference photo, resolved: its label, its file, and the develop the
/// window holds for it unsaved (`None` in the headless session, which holds
/// none for a bench photo).
#[derive(Debug, Clone)]
pub struct RefPhoto {
    pub label: String,
    pub path: PathBuf,
    pub held: Option<Held>,
}

/// The photo at `path` as the photographer knows it, at most `edge` px on
/// its long side: the develop the window holds for it (`held`), else its
/// saved develop — the active card's recipe as the store records it, on that
/// card's master when it has one — else the photo as it opened.
pub fn rendition(path: &Path, held: Option<&Held>, edge: u32) -> Result<image::DynamicImage> {
    let _permit = crate::decode::DecodePermit::acquire();
    if let Some(h) = held {
        return crate::render::render_any(&h.source, &h.recipe, Some(edge), crate::diag::silent());
    }
    match crate::pipeline::saved_recipe_snapshot(path, &crate::diag::photo(path)) {
        Some(mut recipe) => {
            let dir = crate::store::develop_dir(path);
            if dir.is_dir() {
                crate::store::resolve_mask_paths(&mut recipe, &dir);
            }
            let source = crate::store::read_pixel_source(path).map_or_else(|| path.to_path_buf(), |(master, _)| master);
            crate::render::render_any(&source, &recipe, Some(edge), crate::diag::silent())
        }
        None => crate::render::source_pixels(path, Some(edge)),
    }
}

/// [`rendition`] of reference photo `r`, its failure said by the label only:
/// the line reaches the planner, which is never told a file name (the
/// error itself goes to stderr).
fn picture(r: &RefPhoto, edge: u32) -> Result<image::DynamicImage> {
    rendition(&r.path, r.held.as_ref(), edge).map_err(|e| {
        crate::diag::Diag::about(crate::diag::stderr(), &r.path).warn(format!("the reference picture could not be made ({e:#})"));
        anyhow!("the picture of reference photo {} could not be made", r.label)
    })
}

/// The AI edit's named references: each photo's picture as a JPEG at the
/// advisor's edge (the size a library reference's picture is sent at), in
/// the order named.
pub fn edit_references(refs: &[RefPhoto]) -> Result<Vec<NamedReference>> {
    refs.iter()
        .map(|r| {
            let img = picture(r, crate::pipeline::ADVISOR_PREVIEW_EDGE)?;
            let mut jpeg = Vec::new();
            img.to_rgb8().write_to(&mut std::io::Cursor::new(&mut jpeg), image::ImageFormat::Jpeg)?;
            Ok(NamedReference { label: r.label.clone(), jpeg })
        })
        .collect()
}

/// The image model's reference picture for a fill or a reimagine naming
/// `refs` (at most one), or `None` without one. Refused before anything is
/// made or spent when the configured custom endpoint's template has no
/// place for it ([`crate::generative::reference::template_refusal`]). The
/// picture itself — a PNG at the advisor's edge — is made when the call is
/// sent, on the thread that sends it.
pub fn image_reference(cfg: &Config, refs: Vec<RefPhoto>) -> Result<Option<Reference>, String> {
    let Some(r) = refs.into_iter().next() else { return Ok(None) };
    if let Some(why) = crate::generative::reference::template_refusal(cfg) {
        return Err(why);
    }
    Ok(Some(Reference::new(move || crate::generative::encode_png(&picture(&r, crate::pipeline::ADVISOR_PREVIEW_EDGE)?))))
}

//! The reference-library search of ONE develop, and why it found nothing —
//! one place for both analysis answers (the controls chain in
//! `produce_recipe_judged`, the stated look in `develop::produce_develop_with`),
//! so the two load, embed, search and disclose alike.
//!
//! The library is read only when it guides the develop
//! (`GradeRequest::library_style` above zero). Nothing here can fail the
//! develop: every gap degrades to no references, and [`LibrarySearch::gap_note`]
//! is the note that says why (`super::style_gap_note`).

use std::path::Path;

use crate::config::Config;

/// The library as one develop found it.
pub(crate) struct LibrarySearch {
    library: Option<crate::library::Library>,
    query: Option<Vec<f32>>,
    /// Why the library could not be searched (unusable file, embedding off,
    /// the query embedding failed), for the rationale.
    pub(crate) gap: Option<String>,
}

impl LibrarySearch {
    /// Load the library (when it guides this develop) and embed `preview`
    /// as the query through the frame a build stages (`library::query_vector`),
    /// so a query and a stored vector are comparable.
    ///
    /// `preview` is asked for only when the library is loaded and the
    /// embedding is on; a preview that cannot be made is a gap like any other.
    pub(crate) fn open<'p>(
        cfg: &Config,
        req: &super::GradeRequest,
        preview: impl FnOnce() -> anyhow::Result<std::borrow::Cow<'p, image::DynamicImage>>,
        diag: &crate::diag::Diag<'_>,
    ) -> Self {
        let mut gap: Option<String> = None;
        let library = match (req.library_style() > 0.0).then(crate::library::load) {
            Some(crate::library::Loaded::Ready(lib)) => Some(lib),
            Some(crate::library::Loaded::Unusable(err)) => {
                // Once per RUN on stderr — the file is unusable for every photo
                // in it, so naming whichever worker reached it first would
                // misread as "this photo's library". The per-photo half rides
                // the rationale.
                static ONCE: std::sync::Once = std::sync::Once::new();
                let run = diag.rebound(crate::diag::Subject::Run);
                let msg = err.clone();
                ONCE.call_once(move || {
                    run.warn(format!(
                        "reference library unavailable ({msg}) — the Style slider has no effect \
                         until it is rebuilt"
                    ));
                });
                gap = Some(err);
                None
            }
            Some(crate::library::Loaded::Absent) | None => None,
        };
        let query = match &library {
            Some(_) if !req.embed.on() => {
                gap = Some("image embedding is switched off, so the library cannot be searched".into());
                None
            }
            Some(_) => {
                let opts = crate::embed::EmbedOpts::from_config(cfg);
                match preview().and_then(|p| crate::library::query_vector(&opts, &p, &crate::store::store_root())) {
                    Ok(q) => Some(q),
                    Err(e) => {
                        diag.warn(format!("reference search unavailable ({e:#}) — no reference looks for this develop"));
                        gap = Some(crate::rationale::error_line(&e));
                        None
                    }
                }
            }
            None => None,
        };
        LibrarySearch { library, query, gap }
    }

    /// The references for `raw` (the photo itself excluded,
    /// [`crate::library::REFERENCE_COUNT`] at most), or none when the library
    /// could not be searched.
    pub(crate) fn hits(&self, raw: &Path) -> Vec<crate::library::Hit<'_>> {
        match (&self.library, &self.query) {
            (Some(lib), Some(q)) => {
                lib.search(&crate::library::Query { image: q, exclude: Some(raw) }, crate::library::REFERENCE_COUNT)
            }
            _ => Vec::new(),
        }
    }

    /// The library answered and nothing in it shares this photo's scene and
    /// light.
    pub(crate) fn searched_none(&self, hits: &[crate::library::Hit<'_>]) -> bool {
        self.library.is_some() && self.query.is_some() && hits.is_empty()
    }

    /// The disclosure of a develop the library was asked to guide and that
    /// went without references — `super::style_gap_note` over this search,
    /// `found` saying whether a reference reached the model.
    pub(crate) fn gap_note(
        &self,
        req: &super::GradeRequest,
        found: bool,
        hits: &[crate::library::Hit<'_>],
    ) -> Option<crate::rationale::Note> {
        let reference = found.then_some("the references");
        super::style_gap_note(req.library_style(), reference, self.gap.as_deref(), self.searched_none(hits))
    }
}

//! The Workshop's REFERENCE PHOTOS in the window: the bench photos an
//! `adjust`, a `fill` or a `reimagine` names in `refs`, resolved by their
//! letters to their files and to the develop the window holds for them, and
//! handed to the library functions the headless session calls
//! (`workshop::refs`, `pipeline::produce_develop_named`); and the words that
//! say them on the plan card and the step lines.

use crate::panels::workshop_steps::{Await, Started};
use crate::*;
use autoshade::generative::reference::Reference;
use autoshade::rationale::Note;
use autoshade::workshop::refs::{Held, RefPhoto};
use autoshade::workshop::{keys, Outcome, Start, Step};

/// A step's words with the reference photos it names after them; the
/// words alone when it names none.
pub(crate) fn with_refs(lang: Lang, step: &Step, words: String) -> String {
    let refs = step.refs();
    if refs.is_empty() {
        return words;
    }
    let photos = refs.iter().map(|r| crate::panels::workshop_pair::upper(r)).collect::<Vec<_>>().join(", ");
    match step {
        Step::Adjust { .. } => trf(lang, "{step}, after {photos}", &[("step", &words), ("photos", &photos)]),
        _ => trf(lang, "{step}, with photo {photo} as the reference", &[("step", &words), ("photo", &photos)]),
    }
}

fn refused(why: String) -> Started {
    Started::Now(Outcome::failed(Note::new(keys::REFUSED, vec![("why", why)])))
}

impl AutoShadeApp {
    /// The reference photos `refs` names, by their bench letters: each with
    /// its file and the develop the window holds for it unsaved — its
    /// navigation stash, what the user would see on opening it — or none,
    /// when the store's saved develop is the one. The refusal in the user's
    /// words: a letter not on the bench, or the canvas photo itself.
    pub(crate) fn ws_ref_photos(&self, refs: &[String]) -> Result<Vec<RefPhoto>, String> {
        let lang = self.lang;
        let view = &self.workshop.view;
        refs.iter()
            .map(|r| {
                let want = crate::panels::workshop_pair::upper(r);
                match crate::panels::workshop_pair::bench_at(view, &want) {
                    Some(i) if view.active != Some(i) => {
                        let path = view.bench[i].path.clone();
                        let held = self.nav_stash.get(&path).map(|s| Held { source: s.origin.clone().unwrap_or_else(|| path.clone()), recipe: s.recipe.clone() });
                        Ok(RefPhoto { label: want, path, held })
                    }
                    Some(_) => Err(trf(lang, "\"{label}\" is the photo on the canvas itself", &[("label", &want)])),
                    None => Err(trf(lang, "\"{label}\" is not a photo on the bench", &[("label", &want)])),
                }
            })
            .collect()
    }

    /// The image model's reference for a fill or a reimagine naming `refs`
    /// (`None` without one), through the library's one rule
    /// (`workshop::refs::image_reference`): refused before anything starts
    /// when the custom endpoint's template has no place for it.
    pub(crate) fn ws_image_reference(&self, refs: &[String]) -> Result<Option<Reference>, Box<Outcome>> {
        let photos = self.ws_ref_photos(refs).map_err(|why| Box::new(Outcome::failed(Note::new(keys::REFUSED, vec![("why", why)]))))?;
        autoshade::workshop::refs::image_reference(&(self.worker_config())(), photos).map_err(|why| {
            let shown = tr(self.lang, "the image endpoint's template has no place for a reference picture: add the {reference} placeholder to its images, after {image}");
            Box::new(Outcome::failed(Note::new(keys::REFUSED, vec![("why", why), ("shown", shown.to_string())])))
        })
    }

    /// An `adjust` with `refs`: the AI edit guided by the named photos in
    /// place of the library (`pipeline::produce_develop_named`), on the
    /// analysis worker's landing, at the calls an adjust without them makes.
    /// Each photo's picture is made on the worker.
    pub(crate) fn ws_adjust_named(&mut self, step: &Step, adjust_base: Option<EditRecipe>) -> Started {
        let lang = self.lang;
        let Step::Adjust { direction, from, refine, refs } = step else { return refused(tr(lang, "no photo is open").into()) };
        let photos = match self.ws_ref_photos(refs) {
            Ok(p) => p,
            Err(why) => return refused(why),
        };
        let Some(path) = self.src_path.clone() else { return refused(tr(lang, "no photo is open").into()) };
        let current = *from == Start::Current;
        let base = current.then(|| adjust_base.unwrap_or_else(|| self.recipe.clone()));
        let pixels = (current && self.active_on_ai_pixels()).then(|| self.active_variant().and_then(|v| v.origin.clone())).flatten();
        let guide = autoshade::pipeline::Guide::Direction;
        let guidance = self.analysis_guidance(direction.trim(), guide);
        let req = self.grade_request(guide);
        let judge = *refine;
        let calls = if judge { autoshade::pipeline::EDIT_MAX_CALLS } else { 1 };
        self.busy = true;
        self.status = trf(
            lang,
            "adjusting the selected variant with AI: control edits, measured and dosed on this computer — at most {n} analysis-model calls",
            &[("n", &calls.to_string())],
        );
        #[cfg(test)]
        let runner = self.normal.runner;
        let (epoch, flag) = self.arm_cancel();
        let scope = self.model_scope(Some(&flag));
        let cfg = self.worker_config();
        self.analyze_inflight = true;
        self.spawn_worker(
            move || {
                // Test seam: a headless test stands in for the paid chain.
                #[cfg(test)]
                if let Some(run) = runner {
                    return Msg::Analyzed(epoch, Box::new(run(&path, &req)));
                }
                let _mem = crate::budget::heavy_permit(crate::budget::estimate_mb(Some(&path)));
                let cfg = cfg();
                let res = scope.run(|| {
                    let named = autoshade::workshop::refs::edit_references(&photos)?;
                    autoshade::pipeline::produce_develop_named(&path, pixels.as_deref(), &cfg, guidance.as_deref(), base.as_ref(), req, judge, autoshade::diag::stderr(), &named)
                });
                Msg::Analyzed(epoch, Box::new(res))
            },
            move |e| Msg::Analyzed(epoch, Box::new(Err(e))),
        );
        Started::Awaiting(Await::Analyzed(epoch))
    }
}

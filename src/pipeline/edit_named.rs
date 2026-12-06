//! The AI edit's references when the photographer NAMED them (a workshop
//! `adjust` with `refs`): the named photographs take the place of the
//! library's hits for that one develop, and the library is not searched.
//! Each one's picture is always sent, its areas are measured the way a
//! library reference's are when none are stored, and the targets mix them
//! with equal weights at full strength (the photographer asked for that look
//! by name). A named photograph has no stored phrases and no embedding, and
//! none are made: the request costs the calls an edit without references
//! costs.

use std::path::Path;

use anyhow::Result;

use super::{measure_areas, EditSession, EditTools, PreparedReference};
use crate::config::Config;
use crate::recipe::EditRecipe;

/// One reference photograph the photographer named: its bench label (the
/// guides' name in the rationale; never sent) and its picture, a JPEG at the
/// advisor's edge (`workshop::refs::edit_references`).
#[derive(Debug, Clone)]
pub struct NamedReference {
    pub label: String,
    pub jpeg: Vec<u8>,
}

/// The named references prepared as the library's are: numbered in the order
/// named, each shown, its areas measured on its picture under the sky the
/// segmenter cuts there (no areas when it cuts none), all weighted equally.
pub(crate) fn prepare(named: &[NamedReference], tools: &EditTools<'_>) -> Vec<PreparedReference> {
    named
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let areas = image::load_from_memory(&n.jpeg).ok().and_then(|img| {
                let sky = (tools.sky)(&img).ok()?;
                Some(measure_areas(&img, Some(&sky), None).looks)
            });
            PreparedReference { number: i + 1, jpeg: Some(n.jpeg.clone()), areas, phrases: None, weight: 1.0, named: true }
        })
        .collect()
}

/// Were these references named by the photographer (not found in the
/// library)? One develop's references are all one or all the other.
pub(crate) fn named(refs: &[PreparedReference]) -> bool {
    refs.iter().any(|r| r.named)
}

/// The edit session of a develop guided by `named`: the start developed and
/// measured as every session's is, with the named references in place of the
/// library's and their labels as the guides' names.
#[allow(clippy::too_many_arguments)] // the session's own inputs, as `EditSession::prepare` takes them
pub(crate) fn session<'a>(
    raw: &'a Path,
    cfg: &'a Config,
    req: &'a crate::pipeline::GradeRequest,
    direction: Option<&'a str>,
    named: &[NamedReference],
    base: Option<&EditRecipe>,
    tools: &'a EditTools<'a>,
) -> Result<EditSession<'a>> {
    let labels = named.iter().map(|n| n.label.clone()).collect();
    EditSession::from_start(raw, cfg, req, direction, prepare(named, tools), labels, base, tools)
}

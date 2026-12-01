//! The modules reference (docs/MODULES.md) held to the code, so the page a
//! module is written from cannot drift from what the check accepts: the
//! language's functions with their arguments exactly as the language's own
//! table has them, the given names, and every limit's number from its
//! constant — or, where the code holds a range as a literal, from what the
//! check accepts and refuses at its edges.

use super::*;
use crate::formula::{self, CURVE_POINTS_MAX, CURVE_POINTS_MIN, FUNCTIONS, GIVEN, RADIUS_MAX, SCRIPT_MAX_BYTES, STATEMENTS_MAX};

/// The page as LF text ([`crate::lf_text`]): its headings are found by
/// their line breaks.
static PAGE: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| crate::lf_text(include_str!("../../docs/MODULES.md")));

/// The lines under the `### <head>` heading, up to the next heading.
fn section(head: &str) -> Vec<&'static str> {
    let page: &'static str = PAGE.as_str();
    let at = page.find(&format!("\n### {head}\n")).unwrap_or_else(|| panic!("the page has no \"### {head}\""));
    page[at + head.len() + 6..].lines().take_while(|l| !l.starts_with('#')).collect()
}

/// A table's rows under `head`: the first cell without its backticks, and
/// the second cell.
fn rows(head: &str) -> Vec<(String, String)> {
    section(head)
        .into_iter()
        .filter(|l| l.starts_with("| `"))
        .filter_map(|l| {
            let cells: Vec<&str> = l.trim_matches('|').split(" | ").map(str::trim).collect();
            Some((cells.first()?.trim_matches('`').to_string(), cells.get(1)?.to_string()))
        })
        .collect()
}

/// The functions table lists exactly the language's functions, in the
/// language's order, each with its arguments in the language's own words.
/// Catches: a function added to the language and not to the page, or its
/// arguments changed in one place only.
#[test]
fn the_modules_page_lists_exactly_the_languages_functions() {
    let want: Vec<(String, String)> = FUNCTIONS.iter().map(|(n, a)| (n.to_string(), a.to_string())).collect();
    assert_eq!(rows("Functions"), want);
}

/// The given names table lists exactly the names a script is given, in
/// order. Catches: a given name added or renamed in one place only.
#[test]
fn the_modules_page_lists_exactly_the_given_names() {
    let names: Vec<String> = rows("Given names").into_iter().map(|(n, _)| n).collect();
    assert_eq!(names, GIVEN.map(String::from));
}

/// Every limit on the page is the code's: the numbers read from their
/// constants, and the two ranges the check holds as literals (a
/// percentile's p, the noise seed) and the memory estimate's 7 extra planes
/// measured at their edges. Catches: a limit changed in the code and left
/// on the page.
#[test]
fn the_modules_page_states_every_limit_as_the_code_has_it() {
    let limits = section("Limits").join("\n");
    for row in [
        format!("| The longest script | {SCRIPT_MAX_BYTES} bytes |"),
        format!("| The most statements | {STATEMENTS_MAX} |"),
        format!("| The blur radius | above 0, at most {RADIUS_MAX} thousandths of the long edge |"),
        format!("| The points of a curve | {CURVE_POINTS_MIN} to {CURVE_POINTS_MAX} |"),
        "| The p of percentile | 0 to 100 |".to_string(),
        format!("| The seed of noise | a whole number from 0 to {}, written as a number |", u32::MAX),
        format!("| The parameters of a module | {PARAMS_MAX} |"),
        format!("| A module's title | {TITLE_MAX_CHARS} characters |"),
        format!("| A module's description | {DESCRIPTION_MAX_BYTES} bytes |"),
        format!("| A parameter's name | {PARAM_NAME_MAX} characters |"),
        format!("| A module's name | {} characters |", crate::library::NAME_MAX),
    ] {
        assert!(limits.contains(&row), "the limits table lacks {row:?}");
    }
    for text in [
        format!("| `format` | whole number | {FORMAT}."),
        format!("up to {PARAMS_MAX} sliders"),
        format!("At most {PARAMS_MAX} parameters"),
        format!("more than {SCRIPT_MAX_BYTES}"),
        format!("more than {STATEMENTS_MAX}"),
        format!("({TRY_EDGE} pixels on the long edge)"),
        format!("{} MiB is not read", crate::store::MAX_STORE_JSON >> 20),
        "plus 7 more".to_string(),
    ] {
        assert!(PAGE.contains(&text), "the page lacks {text:?}");
    }
    // A parameter may not take a word the formulas already use: the page
    // says so, and the check refuses every given name and every function.
    assert!(PAGE.contains("Not a name that already means something in formulas"), "the parameter name rule");
    for word in GIVEN.iter().copied().chain(FUNCTIONS.iter().map(|(f, _)| *f)) {
        let mut m = super::tests::glow("words");
        m.params[0].name = word.to_string();
        assert!(m.check().unwrap_err().contains("already means something in formulas"), "{word}");
    }
    // The ranges the check holds as literals, at their edges.
    let ok = |s: &str| formula::check(s, &[]).is_ok();
    assert!(ok("out = src * percentile(r, 0)") && ok("out = src * percentile(r, 100)"));
    assert!(!ok("out = src * percentile(r, 101)") && !ok("out = src * percentile(r, -1)"));
    assert!(ok(&format!("out = src * noise({})", u32::MAX)) && !ok(&format!("out = src * noise({})", u64::from(u32::MAX) + 1)));
    // The memory estimate: the script's planes and 7 more, 4 bytes a pixel.
    let c = formula::check("out = src", &[]).unwrap();
    let px = 1u64 << 20;
    assert_eq!(estimate_mb(&c, px), (c.peak_planes as u64 + 7) * 4 + crate::jobs::PER_PHOTO_PEAK_COMMIT_MB);
}

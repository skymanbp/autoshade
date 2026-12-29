#!/usr/bin/env python3
"""i18n alignment audit: tr/trf call sites in src/bin/gui/*.rs vs ZH_ENTRIES in i18n.rs.

The GUI's i18n is an English-skeleton catalogue (see src/bin/gui/i18n.rs): the
English literal at each `tr`/`trf` call site IS the lookup key, and a missing
Chinese entry silently falls back to English. This audit makes that silence
visible — and it is a GATE, not a report:

  * keys with NO zh translation      -> untranslated UI (add a pair)
  * zh entries matching NO call site -> dead or drifted keys (byte-for-byte
                                        mismatch = the translation never fires)
  * dynamic (non-literal) call sites -> every one must match a registered
                                        DYNAMIC_SITES pattern, and every
                                        registered source has its key set
                                        EXTRACTED from the Rust source where
                                        that is mechanical (arrays, label fns,
                                        literal call arguments) — so adding an
                                        enum variant or array entry without a
                                        zh pair fails the audit instead of
                                        silently falling back to English
  * UI literals that bypass tr()     -> flagged unless allow-listed (a button
                                        label passed as a bare string never
                                        reaches the catalogue at all)
  * zh values whose {placeholder}    -> a translation that drops, renames or
    multiset differs from the key       un-duplicates a placeholder renders a
                                        bare sentence or literal braces at
                                        runtime: trf() leaves an unmatched
                                        placeholder visible and never panics
                                        or logs, so only this gate sees it

Known NON-check, on purpose: caller-side trf() ARGS are not compared against
the key's placeholders — persist_postponed builds its args in a runtime Vec
(actions.rs), which no lexical extractor can see without a second registry
to rot.

Exit code 1 when anything is missing/dead/unregistered, so it can gate a
release.  Run: python scripts/audit_i18n.py

Note: en keys may contain CJK-range punctuation (「」 ＋ －) — that renders
via the runtime system-CJK font fallback (installed on every Windows/macOS;
see install_fonts in src/bin/gui/theme.rs), and is house style, not drift.
"""

from __future__ import annotations

import sys
from collections import Counter
from pathlib import Path
import json
import re

REPO = Path(__file__).resolve().parent.parent
# The GUI crate is a module tree (round 12 split); audit every module file so
# tr() call sites moved into new files never escape the gate. i18n.rs itself
# is the catalogue, not a consumer — keep it out of the call-site scan.
_GUI_DIR = REPO / "src" / "bin" / "gui"
_GUI_PARTS = [
    (p.relative_to(REPO).as_posix(), p.read_text(encoding="utf-8"))
    for p in sorted(_GUI_DIR.glob("**/*.rs"))
    if p.name != "i18n.rs"
]
GUI = "\n".join(text for _, text in _GUI_PARTS)


def _gui_file_starts() -> list[tuple[int, str]]:
    """Where each module file begins in the concatenated GUI text, as a
    1-based line number: the files are joined with one "\\n", so a file
    starts one line after the previous file's last line."""
    starts, line = [], 1
    for rel, text in _GUI_PARTS:
        starts.append((line, rel))
        line += text.count("\n") + 1
    return starts


_GUI_STARTS = _gui_file_starts()


def locate(line: int) -> str:
    """`path:line` of a line number measured in the concatenated GUI text —
    the number every scanner below reports — so a finding names the module
    file it sits in rather than an offset into the join."""
    rel, start = _GUI_PARTS[0][0], 1
    for s, r in _GUI_STARTS:
        if s > line:
            break
        start, rel = s, r
    return f"{rel}:{line - start + 1}"
I18N = (_GUI_DIR / "i18n.rs").read_text(encoding="utf-8")
RECIPE = (REPO / "src" / "recipe.rs").read_text(encoding="utf-8")
ADVISOR = (REPO / "src" / "advisor" / "mod.rs").read_text(encoding="utf-8")
RATIONALE = (REPO / "src" / "rationale.rs").read_text(encoding="utf-8")
# the reference library's build phases are named in one table (`STAGE_LABELS`)
LIBRARY = (REPO / "src" / "library" / "build.rs").read_text(encoding="utf-8")
STACK = (REPO / "src" / "stack" / "merge.rs").read_text(encoding="utf-8")
# the Workshop's built-in modules: their window words are the arguments of
# `ui_words(...)` in their descriptor table
BUILTIN = (REPO / "src" / "custom" / "builtin.rs").read_text(encoding="utf-8")
# the plug-ins that come with the app: their words are data, shown through
# `plugin_word`
SHIPPED = [json.loads(p.read_text(encoding="utf-8")) for p in sorted((REPO / "src" / "custom" / "shipped").glob("*.json"))]

# ── Dynamic-key registry ────────────────────────────────────────────────────
# Every `tr(lang, <non-literal>)` call site must match one of these argument
# patterns; an unmatched site fails the audit, forcing new dynamic sources to
# be registered here (and therefore extracted or declared) instead of slipping
# through as an English fallback nobody notices.
DYNAMIC_SITES = [
    (r"^plain\b", "set_canvas_status callers"),
    # `v.kind.label()`: R24-3/R24-4 name a card through a borrowed Variant —
    # the edit-state list rows and `variant_label` (which spells a card's own
    # name, falling back to this label). Same key set, same extraction.
    (r"^(?:self\.variants\[self\.active\]\.|v\.)?kind\.label\(\)", "VariantKind::label"),
    (r"^(?:self\.theme|t)\.label\(\)", "ThemePref::label"),
    (r"^a\.label\(\)", "AccentPref::label"),
    (r"^(?:self\.exp_format|f)\.label\(\)", "ExportFormat::label"),
    # v1.5.0 Track S: the four merges, named in the Stack fold's picker and in
    # the landing line. The labels live in the library beside their persisted
    # spellings (one table, so the two cannot drift), and the extractor below
    # takes that table's LABEL column.
    (r"^(?:self\.stack_kind|k|kind)\.label\(\)", "StackKind::label"),
    # S2: the library build's phase names (`library::BuildStage::label`), rendered
    # by the AI panel's progress line and the status bar.
    (r"^stage\.label\(\)", "BuildStage::label"),
    # R22-7 export DESTINATION labels. `ExportDest::Ask.label()` is the export
    # summary naming the ask-state through the same table rather than owning a
    # second spelling of it, so it belongs on this pattern too.
    (r"^(?:self\.exp_dest|d|ExportDest::Ask)\.label\(\)", "ExportDest::label"),
    (r"^EXPORT_SPACES\[", "EXPORT_SPACES"),
    (r"^CROP_ASPECTS\[", "CROP_ASPECTS"),
    # v1.5.0 F6. Both key sets are extracted from their own named arrays in
    # DYNAMIC_SOURCES above, so a seventh Upright mode or a fourth solver note
    # still fails the zh check; these two entries only say that the call-site
    # SPELLINGS are the known ones.
    (r"^MODES\[", "Upright modes"),
    (r"^upright_note\b", "Upright solver notes"),
    (r"^what\b", "clipping-triangle what"),
    # A mask part's delete refused: the reason `mask_without_base` returns
    # (util.rs), shown as the bin's hover; key set extracted below.
    (r"^why\b", "mask_without_base refusals"),
    (r"^name\b", "named rows (CURVE_CHANNELS / HSL_BANDS / GRADE_VIEWS / MaskRole)"),
    (r"^label\b", "AI segmentation labels"),
    (r"^en\b", "MaskRole::en_name"),
    (r"^busy_key\b", "persist_postponed keys"),
    (r"^(?:autoshade::)?advisor::decision_key\(", "advisor Decision keys"),
    # develop.rs (draw-time notes render) and workers.rs render_retouch_note
    # (heal-tail notes at landing) both interpolate rationale Note templates
    # (L12#2B) — the key set itself is extracted from rationale::keys above.
    (r"^(?:n|note)[.]key", "rationale Note keys"),
    # …and the same templates named DIRECTLY by their constant, which is what
    # a surface does when it renders one note rather than a report's whole
    # note list (S2: `described_note` in workers.rs). Same key set, same
    # extraction — `("impl_fn", "rationale", "pub mod keys", "mod keys")`.
    (r"^(?:autoshade::)?rationale::keys::", "rationale::keys constants"),
    # v1.10.0: the image role's API-style picker (`util::api_family_picker`)
    # names its three values from one table, `CHOICES`, whose label column
    # is extracted below; the fallback spelling reads the table by index.
    (r"^CHOICES\[", "api_family_picker choices"),
    (r"^\[", "inline literal array"),
    # Phase 3 part 5: the built-in modules' rows are drawn from their
    # descriptors (`custom::builtin::ALL`); the key set is extracted from the
    # descriptor table's `ui_words(...)` arguments below.
    (r"^(?:b|button)\.(?:title|description|hover)$", "built-in module words"),
    (r"^switch_title$", "built-in module switch titles"),
]

# Key sets extracted mechanically from the Rust source. Each entry names an
# anchor that must exist (a missing anchor = the source moved/renamed = the
# registry drifted = fail) and yields at least one letter-bearing literal.
#   ("array", src, "const NAME")      literals inside the [...] initialiser
#   ("impl_fn", src_name, "impl Type", "fn name")  literals inside the fn body
#   ("calls", src, "name(")           literal FIRST arguments of name(...)
#   ("tuple_col", src, "const NAME", i)  the i-th literal of each (...) row
DYNAMIC_SOURCES = [
    ("array", "gui", "const CURVE_CHANNELS"),
    # Round-12 L16-7: the GUI re-exports the recipe's own band table (one
    # source of truth), so the literal array now lives in recipe.rs.
    ("array", "recipe", "pub const HSL_BANDS"),
    ("array", "gui", "const GRADE_VIEWS"),
    ("array", "gui", "const EXPORT_SPACES"),
    ("array", "gui", "const CROP_ASPECTS"),
    # v1.5.0 F6: the Upright dropdown's six modes, and the three answers to
    # "which side solved this photo" — both named arrays so a seventh mode or
    # a fourth answer without a zh pair fails this gate.
    ("array", "gui", "const MODES"),
    ("array", "gui", "const UPRIGHT_NOTES"),
    ("impl_fn", "gui", "impl VariantKind", "fn label"),
    # v1.5.0 Track S. `fn label` itself reads the SPELLINGS table and holds no
    # literal of its own, and that table's other column is a PERSISTED format
    # that must never be translated — so the label column is taken by index
    # rather than the whole array. A fifth merge without a zh pair fails the
    # gate the way a fourth export destination does.
    ("tuple_col", "stack", "const SPELLINGS", 1),
    # v1.10.0: the API-style picker's (value, label) rows — the value column
    # is the persisted `image_api_family` spelling, never translated, so the
    # label column is taken by index as the stack merges' is. A fourth
    # family without a zh pair fails the gate.
    ("tuple_col", "gui", "const CHOICES", 1),
    ("impl_fn", "gui", "impl ThemePref", "fn label"),
    ("impl_fn", "gui", "impl AccentPref", "fn label"),
    # 阶段4 delivery format+depth labels (model.rs); a sixth variant without
    # a zh pair fails the gate.
    ("impl_fn", "gui", "impl ExportFormat", "fn label"),
    # R22-7 delivery DESTINATION labels (model.rs); a fourth destination
    # without a zh pair fails the gate the same way.
    ("impl_fn", "gui", "impl ExportDest", "fn label"),
    ("impl_fn", "recipe", "impl MaskRole", "fn en_name"),
    # Library-build phase names; a fifth stage without a zh pair fails the
    # gate the same way a fourth export destination does.
    ("array", "library", "const STAGE_LABELS"),
    # decision_key is a free fn; the "impl_fn" extractor only needs the fn's
    # body braces, so anchoring on the pub declaration works the same way.
    ("impl_fn", "advisor", "pub fn decision_key", "fn decision_key"),
    # The reasons a mask part's base delete is refused: the `Err` literals of
    # this free fn, so a new refusal without a zh pair fails the gate.
    ("impl_fn", "gui", "pub(crate) fn mask_without_base", "fn mask_without_base"),
    # The rationale note templates live in ONE module by contract, so a new
    # note key without a zh pair fails this gate (L12#2B).
    ("impl_fn", "rationale", "pub mod keys", "mod keys"),
    # …and the enumerated ARGUMENT values, in ONE module for the same reason:
    # a new one without a zh pair fails this gate (A5).
    ("impl_fn", "rationale", "pub mod values", "mod values"),
    ("calls", "gui", "set_canvas_status("),
    # persist_postponed's key is its SECOND argument (after the error), so
    # the plain first-arg collector cannot see it: this kind takes the first
    # string literal ANYWHERE inside each call's parens.
    ("call_str", "gui", "persist_postponed("),
    # …and its words alone, for the save that has more to say.
    ("call_str", "gui", "postponed_words("),
    # The built-in modules' window words: only the `ui_words("...")`
    # literals of the descriptor table are keys (names, step words and
    # commands are not), so a new built-in without a zh pair fails the gate.
    ("calls", "builtin", "ui_words("),
]

# Dynamic keys whose Rust source offers nothing mechanical to anchor on
# (values assembled inline at scattered sites). Keep this list SHORT — prefer
# a DYNAMIC_SOURCES extractor whenever the values live in one named place.
DECLARED_DYNAMIC = [
    # clipping-triangle `what`
    "highlight clip", "shadow crush",
    # AI segmentation labels (segment_mask / add_ai_mask `label` argument)
    "Sky", "Subject",
    # zone table (Original, Some(0.0)) rows / base-mask default name
    "Original",
    # rationale::keys::HEAL_NOTE_SEP — pure punctuation, so the lettered()
    # filter keeps it out of the mod-keys extraction; declared instead.
    "; ",
]

# ── Literal-bypass allowlist ────────────────────────────────────────────────
# Letter-bearing strings legitimately passed to UI text constructors WITHOUT
# tr(): product names and cross-language technical jargon only. Anything else
# flagged below needs `tr(lang, ...)` + a ZH_ENTRIES pair. A listed literal
# that no longer occurs anywhere is reported as dead so the list cannot rot.
ALLOWED_BYPASS = {
    "AutoShade",   # product name, never translated
    "JPEG",       # file-format jargon
    "2560px",     # pixel-size option; its lettered siblings ARE translated
    "Esc",        # keyboard key name (house style, like the shortcut combos)
    "Enter",      # keyboard key name, the same rule
}

SRC = {"gui": GUI, "recipe": RECIPE, "advisor": ADVISOR, "rationale": RATIONALE,
       "library": LIBRARY, "stack": STACK, "builtin": BUILTIN}


def parse_literal(src: str, i: int) -> tuple[str, int]:
    """src[i] == '"' — decode a Rust string literal (escapes + `\\<newline>`
    line continuation, which also swallows leading whitespace)."""
    out: list[str] = []
    i += 1
    while i < len(src):
        c = src[i]
        if c == "\\":
            nxt = src[i + 1]
            if nxt == "\n":
                i += 2
                while i < len(src) and src[i] in " \t":
                    i += 1
                continue
            out.append({"n": "\n", "t": "\t", '"': '"', "\\": "\\", "'": "'"}.get(nxt, "\\" + nxt))
            i += 2
        elif c == '"':
            return "".join(out), i + 1
        else:
            out.append(c)
            i += 1
    raise ValueError("unterminated literal")


def lettered(lit: str) -> bool:
    return any(ch.isascii() and ch.isalpha() for ch in lit)


def skip_call(src: str, i: int) -> int:
    """src[i] == '(' — index just past the matching ')'."""
    depth = 1
    i += 1
    while i < len(src) and depth:
        c = src[i]
        if c == '"':
            _, i = parse_literal(src, i)
            continue
        if src.startswith("//", i):
            i = src.index("\n", i)
            continue
        if c == "(":
            depth += 1
        elif c == ")":
            depth -= 1
        i += 1
    return i


def tr_keys(src: str) -> tuple[set[str], list[tuple[int, str]]]:
    """Literal keys + (line, argument-expression) for every dynamic site."""
    keys: set[str] = set()
    dynamic: list[tuple[int, str]] = []
    for m in re.finditer(r"\btrf?\(", src):
        s = m.start()
        if s > 0 and (src[s - 1].isalnum() or src[s - 1] == "_"):
            continue
        i = m.end()
        depth = 0  # skip the lang argument to its comma at depth 0
        while i < len(src):
            c = src[i]
            if c == "(":
                depth += 1
            elif c == ")":
                if depth == 0:
                    break
                depth -= 1
            elif c == "," and depth == 0:
                break
            i += 1
        if i >= len(src) or src[i] != ",":
            continue
        i += 1
        while i < len(src) and src[i] in " \n\r\t":
            i += 1
        if i < len(src) and src[i] == '"':
            keys.add(parse_literal(src, i)[0])
        else:
            # Capture the full argument expression (to the call's close or the
            # next top-level comma) so DYNAMIC_SITES can match on it exactly.
            j, depth = i, 0
            while j < len(src):
                c = src[j]
                if c == '"':
                    _, j = parse_literal(src, j)
                    continue
                if c in "([{":
                    depth += 1
                elif c in ")]}":
                    if depth == 0:
                        break
                    depth -= 1
                elif c == "," and depth == 0:
                    break
                j += 1
            expr = " ".join(src[i:j].split())
            line = src.count("\n", 0, m.start()) + 1
            dynamic.append((line, expr))
    return keys, dynamic


def zh_pairs(src: str) -> list[tuple[str, str]]:
    """(english key, chinese value) pairs of ZH_ENTRIES, in order (anchor on
    the DECLARATION — doc comments reference the name earlier in the file)."""
    j = src.index("[", src.index("static ZH_ENTRIES"))
    end = src.index("\n];", j)
    lits: list[str] = []
    while j < end:
        if src[j] == '"':
            lit, j = parse_literal(src, j)
            lits.append(lit)
        elif src[j] == "/" and src[j + 1] == "/":
            j = src.index("\n", j)
        else:
            j += 1
    if len(lits) % 2:
        raise SystemExit("ZH_ENTRIES parse drift: odd literal count")
    return list(zip(lits[0::2], lits[1::2]))


def shipped_words() -> set[str]:
    """Every word of the shipped plug-ins the window shows."""
    words: set[str] = set()
    for s in SHIPPED:
        m = s["module"]
        words |= {m["title"], m["description"], *(p["title"] for p in s["presets"])}
        for p in m["params"]:
            words |= {p["title"], *p.get("choices", [])}
    if not words:
        raise SystemExit("no shipped plug-in was read: the folder moved")
    return {x for x in words if lettered(x)}


PLACEHOLDER = re.compile(r"\{([^{}]*)\}")


# Codepages a Windows console picks by default in the two places this project
# is edited from.  A translation that was WRITTEN through one of them is not
# corrupt in a way any Rust gate can see: the bytes are still valid UTF-8, they
# just spell unrelated hanzi.
MOJIBAKE_CODEPAGES = ("gbk", "big5", "cp1252", "latin-1")


def mojibake_values(pairs: list[tuple[str, str]]) -> list[str]:
    """zh values that are UTF-8 text ENCODED THROUGH a legacy codepage.

    S1 shipped 16 of these (a GBK console): every one compiled, rendered and
    passed the placeholder and coverage gates, because mojibake of Chinese IS
    Chinese - just the wrong Chinese.  Two carried U+FFFD, which the Rust-side
    catalogue test now refuses; the other 14 were invisible to every gate in
    the repository.

    The test is a round trip, and it is nearly one-way: take the value, encode
    it back to the codepage, and read the bytes as UTF-8.  Mangled text returns
    the original sentence.  Genuine Chinese almost never does - its codepage
    bytes have to happen to form a valid UTF-8 sequence AND decode to CJK - so
    a false positive needs a coincidence, while a true positive is the exact
    accident this guards.
    """
    bad = []
    for en, zh in pairs:
        if not any(ord(c) > 127 for c in zh):
            continue
        for cp in MOJIBAKE_CODEPAGES:
            try:
                back = zh.encode(cp).decode("utf-8")
            except (UnicodeEncodeError, UnicodeDecodeError):
                continue
            # It only counts as a recovery if what comes back is text of the
            # same kind: a value that round-trips into ASCII noise is a
            # coincidence, not a mangled sentence.
            if back != zh and any("\u4e00" <= c <= "\u9fff" for c in back):
                bad.append(f"{en!r} -> {zh!r} is {cp}-mangled UTF-8 of {back!r}")
                break
        if "\ufffd" in zh:
            bad.append(f"{en!r} -> {zh!r} carries U+FFFD (irrecoverable mangling)")
    return bad


def placeholder_mismatches(pairs: list[tuple[str, str]]) -> list[str]:
    """zh values whose {placeholder} MULTISET differs from their en key's.
    A dropped placeholder renders a bare sentence, a renamed one prints
    literal braces — trf() leaves unmatched placeholders visible and never
    panics (i18n.rs docs), so only this gate sees the damage. Multiset, not
    set: "{n} of {n}" needs {n} twice (repeated_placeholders_all_expand).
    A bare `{` with no closer is NOT a placeholder — that matches trf()'s
    own runtime rule; do not tighten this past what the runtime does.
    Self-check first (the font gate's notdef idiom): a broken regex must
    fail HERE, never pass by extracting nothing from every pair."""

    def counts(s: str) -> Counter[str]:
        return Counter(PLACEHOLDER.findall(s))

    assert counts("{n} of {n}") != counts("{n} 次"), \
        "placeholder self-check: a dropped repeat must be flagged"
    assert counts("{a} {b}") == counts("{b}{a}"), \
        "placeholder self-check: reordering must NOT be flagged"
    out: list[str] = []
    for en, zh in pairs:
        a, b = counts(en), counts(zh)
        if a != b:
            out.append(f"{en!r}: en-only {dict(a - b)}, zh-only {dict(b - a)}")
    return out


def block_literals(src: str, start: int, opener: str, closer: str) -> set[str]:
    """Letter-bearing literals inside the first opener..closer block at/after
    `start` (comments skipped, nesting respected)."""
    i = src.index(opener, start)
    depth = 0
    out: set[str] = set()
    while i < len(src):
        c = src[i]
        if src.startswith("//", i):
            i = src.index("\n", i)
            continue
        if c == '"':
            lit, i = parse_literal(src, i)
            if lettered(lit):
                out.add(lit)
            continue
        if c == opener:
            depth += 1
        elif c == closer:
            depth -= 1
            if depth == 0:
                return out
        i += 1
    raise SystemExit(f"unclosed block after offset {start}")


def extract_source_keys() -> tuple[set[str], list[str]]:
    """Run every DYNAMIC_SOURCES extractor; a missing anchor or an empty
    extraction is registry drift and fails the audit."""
    wanted: set[str] = set()
    problems: list[str] = []
    for spec in DYNAMIC_SOURCES:
        kind, src_name, anchor = spec[0], spec[1], spec[2]
        src = SRC[src_name]
        at = src.find(anchor)
        if at < 0:
            problems.append(f"{src_name}: anchor {anchor!r} not found (source moved/renamed?)")
            continue
        if kind == "array":
            # Scan from the `=`: `const NAME: [&str; 8] = [...]` — starting at
            # the anchor itself would open on the TYPE's `[` and extract nothing.
            got = block_literals(src, src.index("=", at), "[", "]")
        elif kind == "impl_fn":
            fn_at = src.find(spec[3], at)
            if fn_at < 0:
                problems.append(f"{src_name}: {spec[3]!r} not found inside {anchor!r}")
                continue
            got = block_literals(src, fn_at, "{", "}")
        elif kind == "tuple_col":  # the i-th literal of each (...) row
            got = set()
            i, col = src.index("=", at), spec[3]
            end = src.index("];", i)
            while True:
                start = src.find("(", i)
                if start < 0 or start > end:
                    break
                lits, j = [], start + 1
                while j < len(src) and src[j] != ")":
                    if src[j] == '"':
                        lit, j = parse_literal(src, j)
                        lits.append(lit)
                        continue
                    j += 1
                if col < len(lits) and lettered(lits[col]):
                    got.add(lits[col])
                i = j
        elif kind == "calls":  # literal FIRST arguments only
            got = set()
            for m in re.finditer(re.escape(anchor), src):
                i = m.end()
                while i < len(src) and src[i] in " \n\r\t":
                    i += 1
                if i < len(src) and src[i] == '"':
                    lit, _ = parse_literal(src, i)
                    if lettered(lit):
                        got.add(lit)
        else:  # call_str: first string literal ANYWHERE inside the call parens
            got = set()
            for m in re.finditer(re.escape(anchor), src):
                i, depth = m.end(), 1
                while i < len(src) and depth:
                    c = src[i]
                    if src.startswith("//", i):
                        i = src.index("\n", i)
                        continue
                    if c == '"':
                        lit, _ = parse_literal(src, i)
                        if lettered(lit):
                            got.add(lit)
                        break
                    if c == "(":
                        depth += 1
                    elif c == ")":
                        depth -= 1
                    i += 1
        if not got:
            problems.append(f"{src_name}: {anchor!r} extracted no keys (drift?)")
        wanted |= got
    return wanted, problems


def literal_bypasses(src: str) -> list[tuple[int, str]]:
    """Letter-bearing literals handed straight to UI text constructors —
    text the catalogue can never translate. Literals inside tr()/trf()/
    format!() sub-calls are the translated path and are skipped."""
    # `menu_button` joined the list with R22-7's export split button. Its own
    # label there is a bare 「▾」 — no ASCII letters, so `lettered()` keeps it out
    # — but the WIDGET KIND has to be scanned or the next menu label ships
    # untranslated through a hole this gate was supposed to close.
    ctor = re.compile(
        r"(?:\.(?:small_button|button|menu_button|label|heading|selectable_label"
        r"|on_hover_text|checkbox|radio_value|selectable_value|hyperlink_to|text)"
        r"|RichText::new|Window::new"
        # R38: the button vocabulary (src/bin/gui/buttons.rs) is a set of free
        # functions, so a label reaches the screen through none of the methods
        # above — scan them too, or a bare label would ship untranslated.
        r"|\b(?:action|action_in|primary|primary_in|primary_button|toggle_in|glyph|glyph_toggle"
        # 2026-11-17: the row verbs, and the helpers the controls panel's
        # checkboxes, notes, dropdown names and block captions now go through
        # — `.checkbox(` and `.label(` above no longer see those call sites.
        r"|action_row|primary_row|check|check_if|steady_note|steady_label|row_label"
        r"|sub_caption|group_caption))\s*\("
    )
    skip_callee = re.compile(r"(?:\btrf?|format!)\s*\($")
    out: list[tuple[int, str]] = []
    for m in ctor.finditer(src):
        i, depth = m.end(), 1
        while i < len(src) and depth:
            c = src[i]
            if src.startswith("//", i):
                i = src.index("\n", i)
                continue
            if c == '"':
                lit, i = parse_literal(src, i)
                if lettered(lit) and lit not in ALLOWED_BYPASS:
                    out.append((src.count("\n", 0, i) + 1, lit))
                continue
            if c == "(":
                if skip_callee.search(src[max(0, i - 12): i + 1]):
                    i = skip_call(src, i)
                    continue
                depth += 1
            elif c == ")":
                depth -= 1
            i += 1
    return out


def worker_side_translations(src: str) -> list[tuple[int, str]]:
    """tr()/trf() lexically inside a spawn_worker(...) call (L12#4): the
    result string would be rendered with the language captured at SPAWN,
    stale by the time a minutes-long worker lands. Workers return typed
    FACTS; the landings translate with the live language. Self-check: the
    detector must flag a synthetic body, or a broken regex passes forever."""
    probe = 'x.spawn_worker(move || { let s = tr(lang, "k"); Msg::X(s) }, |e| Msg::X(e))'
    assert worker_bodies_hits(probe), "worker-translation self-check: the probe must flag"
    return worker_bodies_hits(src)


def worker_bodies_hits(src: str) -> list[tuple[int, str]]:
    out: list[tuple[int, str]] = []
    for m in re.finditer(r"\bspawn_worker\s*\(", src):
        start = m.end() - 1
        body = src[start:skip_call(src, start)]
        for t in re.finditer(r"\btrf?\(", body):
            if t.start() > 0 and (body[t.start() - 1].isalnum() or body[t.start() - 1] == "_"):
                continue
            line = src.count("\n", 0, start + t.start()) + 1
            out.append((line, " ".join(body[t.start():t.start() + 60].split())))
    return out


def main() -> int:
    # The house pattern its two sibling scripts already carry (check_docs.py,
    # subset_gui_fonts.py) and this one was missing: a redirected Windows stdout
    # gets the ANSI codepage, and everything printed below is quoted back OUT OF
    # UTF-8 SOURCE. A missing key whose text held a single character that CP936
    # cannot encode (`²` is the one this was caught with) made `print` raise
    # UnicodeEncodeError mid-report, so the gate died at the FIRST finding it
    # had to quote — the report stopped there and the checks
    # after it (dead keys, bypasses, placeholder mismatches) never ran. A crash
    # is not a verdict. `errors="replace"` keeps that true even for a stream
    # that genuinely cannot carry the character.
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    keys, dynamic = tr_keys(GUI)
    pairs = zh_pairs(I18N)
    zh = [en for en, _ in pairs]
    zh_set = set(zh)
    dupes = sorted({k for k in zh if zh.count(k) > 1})
    ph_bad = placeholder_mismatches(pairs)

    extracted, source_problems = extract_source_keys()
    # Inline literal arrays carry their key set IN the site expression.
    inline_keys: set[str] = set()
    unregistered: list[tuple[int, str]] = []
    for line, expr in dynamic:
        hit = next((name for pat, name in DYNAMIC_SITES if re.search(pat, expr)), None)
        if hit is None:
            unregistered.append((line, expr))
        elif hit == "inline literal array":
            j = 0
            while j < len(expr):
                if expr[j] == '"':
                    lit, j = parse_literal(expr, j)
                    if lettered(lit):
                        inline_keys.add(lit)
                else:
                    j += 1

    dynamic_keys = extracted | inline_keys | set(DECLARED_DYNAMIC) | shipped_words()
    wanted = keys | dynamic_keys
    missing = sorted(k for k in wanted if k not in zh_set)
    dead = sorted(k for k in zh_set if k not in wanted)
    bypass = literal_bypasses(GUI)
    moji = mojibake_values(pairs)
    dead_allow = sorted(a for a in ALLOWED_BYPASS if a not in GUI)

    print(f"{len(keys)} literal keys + {len(dynamic_keys)} dynamic keys "
          f"({len(extracted)} extracted / {len(inline_keys)} inline / "
          f"{len(DECLARED_DYNAMIC)} declared); {len(zh)} zh entries; "
          f"{len(dynamic)} dynamic call sites")
    for title, items in [("DUPLICATE zh keys", dupes),
                         ("keys with NO zh translation", missing),
                         ("zh entries matching NO call site", dead),
                         ("dynamic-source registry problems", source_problems),
                         ("dead ALLOWED_BYPASS entries", dead_allow),
                         ("zh values whose {placeholder} multiset differs",
                          ph_bad),
                         ("zh values that are legacy-codepage MOJIBAKE",
                          moji)]:
        print(f"\n== {len(items)} {title} ==")
        for k in items:
            print("  " + repr(str(k)[:100]))
    print(f"\n== {len(unregistered)} UNREGISTERED dynamic call sites ==")
    for line, expr in unregistered:
        print(f"  {locate(line)}: {expr[:80]}")
    print(f"\n== {len(bypass)} UI literals bypassing tr() ==")
    for line, lit in bypass:
        print(f"  {locate(line)}: {lit[:80]!r}")
    worker_tr = worker_side_translations(GUI)
    print(f"\n== {len(worker_tr)} tr()/trf() inside spawn_worker closures ==")
    for line, snippet in worker_tr:
        print(f"  {locate(line)}: {snippet}")
    bad = (dupes or missing or dead or source_problems or dead_allow
           or unregistered or bypass or ph_bad or worker_tr or moji)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())

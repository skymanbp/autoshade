# -*- coding: utf-8 -*-
"""v1.19.4: the rules this release adds, each broken once in a clean detached copy of the code commit (rel1194/mut)
and the test that guards it seen to turn red. The breaks are the ones the stages of the work wrote for themselves
(layers-tools/<stage>/mutate*.py: A2 the render engine, B the library, C the window, fix and fix2 the two fix passes
over all of them), so this file does not repeat them: it holds the table of rounds (one stage script with its argument, and the
tests that round aims at) and runs a stage script against the clean copy.

A stage script is never run as it stands: its own rep.py writes into the lane D:/.../autoshade/layers. Here the
module `rep` is replaced by the one below, which writes into the clean copy only and, where a text no longer occurs
exactly once (the code moved since that stage), names it and goes on instead of stopping.

`collect` copies the stage scripts and their notes into release-1194/stages/, so the round can still run after the
lane's tools folder is deleted; every other command reads that copy.

The edits written for an earlier state of the code are known (KNOWN below): each is replaced by an edit aimed at
where the rule lives now, but for one whose rule is broken the other way round by b/mutate3.py. Any other text that
does not apply is a failure of the round.

usage: mutate_1194.py collect            copy the stage scripts (from $STAGE_TOOLS, default layers-tools)
       mutate_1194.py table              every collected stage script has a row here, or exit 5 with its name
       mutate_1194.py rounds             the round names, in order
       mutate_1194.py names <round> <lib|gui>      the test names it aims at (BASE: every round's)
       mutate_1194.py apply <round>      exit 0 all applied, 6 some text did not apply (named), 3 nothing applied
       mutate_1194.py expect <round> <lib|gui> <log>     RED / GREEN / NOT RUN / BUILD FAILED, exit 0 only if as aimed"""
import glob
import os
import re
import runpy
import shutil
import sys
import types

sys.stdout.reconfigure(encoding="utf-8")
sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__)).replace(chr(92), "/")
TREE = "D:/Projects/.worktrees/autoshade/rel1194/mut/"
STAGES = HERE + "/stages/"
TOOLS = os.environ.get("STAGE_TOOLS", "D:/Projects/.worktrees/autoshade/layers-tools").replace(chr(92), "/").rstrip("/") + "/"

# (round, stage script, its arguments, {"lib": [tests], "gui": [tests]}). The tests are the ones that turned red in
# the stage's own mutation run (layers-tools/logs/): a2t_mut (a2), b1mut (b1), b2mut (b2), fixmut (b3), c1m1 (c1a-1,
# c1a-2), c1m2 (c1a-3), c2m1 (c1b-1, c1b-2), c2z1 (c1b-3), c3m1 (c2-1 to c2-3), fx_m1 (fix-1, fix-3), fx_m3 (fix-2,
# which did not compile in fx_m1 and missed the stored card in fx_m2, both corrected since), fx_m_lib (fix-lib). In the
# c2-* and fix-* rounds they are also the ones the script's comments name; what else turned red is said at the round.
# The names are those of the branch tip a561f8d. The fix pass came after the c* runs: it renamed three of their tests,
# and edited the c/ scripts and b/mutate2.py (its src/workshop/run.rs edit) so that every replacement but the two in
# KNOWN is found again; those edited rounds (b2 and every c*) have not been run since, and b2's re-aimed payload.rs
# edit has never been compiled. This release's run is their first proof on the final code.
# A later stage's script gets its rows here before the round is run; `table` refuses until it has them.
ROUNDS = [
    ("a2", "a2/mutate.py", [TREE + "src/render/develop.rs"], {"lib": [
        "a_neutral_manual_layer_leaves_every_picture_of_its_base_to_the_bit",
        "the_lens_blur_blurs_what_the_manual_layer_made",
        "a_manual_slider_move_keeps_the_base_passs_mask_frames",
        "the_manual_pass_reads_the_cards_white_and_mask_scale"]}),
    ("b1", "b/mutate.py", [], {"lib": [
        "the_backup_gate_sees_a_nested_rasters_bytes_and_not_the_layer_in_focus",
        "a_develop_cut_before_a_mask_is_cut_in_the_layer_in_focus",
        "a_range_masks_coverage_is_judged_on_the_layer_it_belongs_to",
        "a_quarter_turn_turns_and_repoints_both_layers_rasters",
        "the_frame_migration_rewrites_and_repoints_both_layers_rasters",
        "a_discarded_candidate_never_takes_a_raster_the_kept_recipes_other_layer_draws",
        "release_unselected_rasters_keeps_exactly_what_the_kept_recipe_references",
        "both_layers_ai_masks_get_their_alpha_or_a_reason",
        "both_layers_face_masks_are_outlined_and_each_skin_seed_is_its_own_layers",
        "a_photo_with_no_face_leaves_no_intent_in_either_layer",
        "keep_skin_natural_holds_both_layers_whichever_is_in_focus",
        "a_two_layer_paste_strips_and_counts_both_layers_photo_bound_masks",
        "an_older_payloads_nested_masks_are_carried_over_once_with_the_top_levels",
        "both_spellings_of_a_two_layer_develop_render_one_picture",
        "a_neutral_manual_layer_keeps_the_light_above_white"]}),
    # a_two_layer_develop_leaves_... is aimed in b3: the edit that broke it here no longer applies (KNOWN)
    ("b2", "b/mutate2.py", [], {"lib": [
        "a_refine_of_a_two_layer_develop_spells_one_layer_and_shows_both",
        "the_mask_cutter_is_not_handed_the_other_layers_masks",
        "an_adjust_of_a_two_layer_develop_keeps_the_other_layer_and_never_spells_it",
        "both_spellings_of_a_two_layer_develop_write_the_same_file",
        "the_crs_settings_describe_the_base_layer_alone",
        "only_a_manual_layer_that_changes_the_picture_is_an_export_loss",
        "the_payload_brings_back_both_layers_and_both_layers_rasters",
        "a_manual_focus_payload_is_reconciled_against_its_base_layer",
        "a_payload_nested_past_two_layers_is_bounded_on_the_way_in",
        "the_white_balance_compared_with_a_sidecar_is_the_base_layers",
        "a_turn_on_a_two_layer_card_keeps_and_exports_both_layers"]}),
    ("b3", "b/mutate3.py", [], {"lib": [
        "a_two_layer_develop_leaves_and_comes_back_through_the_xmp_in_either_form",
        "every_mask_whose_raster_is_left_out_is_named_once_in_its_own_layer",
        "a_reference_finished_in_a_manual_layer_is_told_no_settings"]}),
    # the_switch_is_one_undo_step_... is broken in this round too, but was seen red alone, in c1a-3
    ("c1a-1", "c/mutate.py", ["1"], {"gui": [
        "the_layer_row_stands_on_the_cards_it_is_about_and_on_no_other",
        "a_layer_move_that_does_not_apply_does_nothing",
        "the_layers_stay_put_while_a_mask_job_is_in_flight",
        "editing_on_top_keeps_the_picture_and_zeroes_the_sliders",
        "a_layer_switch_ends_the_brush_session_and_says_so",
        "a_dropped_develop_layer_is_said_in_a_line_of_its_own",
        "the_unsaved_check_and_the_layer_row_copy_no_recipe",
        "reset_resets_the_layer_in_focus_and_says_which",
        "a_layer_in_focus_changes_no_saved_mark",
        "an_ai_image_draws_no_lens_profile_ticks"]}),
    ("c1a-2", "c/mutate.py", ["2"], {"gui": [
        "a_save_keeps_the_layer_in_focus_and_reads_as_saved_in_either",
        "a_layer_in_focus_changes_no_saved_mark",
        "reset_resets_the_layer_in_focus_and_says_which",
        "the_unsaved_check_and_the_layer_row_copy_no_recipe"], "lib": [
        "only_two_different_spellings_of_a_develop_are_worth_a_copy",
        "clearing_a_layer_neutralises_the_one_in_focus_and_nothing_else"]}),
    ("c1a-3", "c/mutate.py", ["3"], {"gui": ["the_switch_is_one_undo_step_and_no_unsaved_work"]}),
    # the Workshop's reset is no longer broken in these: it now takes both layers off, and fix-1 breaks that
    ("c1b-1", "c/mutate_c1b.py", ["1"], {"gui": [
        "the_eyedropper_over_the_base_makes_the_spot_grey_in_the_finished_picture",
        "a_range_reference_is_the_picture_before_its_mask_in_its_own_layer",
        "sharpening_shows_and_writes_the_default_of_the_picture_its_layer_develops",
        "the_colour_field_row_belongs_to_the_base_look",
        "masks_cut_for_both_layers_land_in_every_copy_whatever_its_focus",
        "the_open_path_and_the_import_count_the_same_masks_of_one_xmp",
        "the_portraits_panel_knows_the_people_found_in_the_other_layer",
        "the_one_click_result_is_not_put_on_top_of_itself"]}),
    # a_fill_is_shown_... was not run with this edit; the script's comment names it since the fix pass moved the edit into
    # the recipe the fill and the eyedropper now share (c2-1 breaks the fill's own call of it, seen red).
    # sharpening_shows_and_writes_... was red here too (a side effect of the nr_detail edit), aimed at by no comment of
    # this round; c1b-1 aims at it.
    ("c1b-2", "c/mutate_c1b.py", ["2"], {"gui": [
        "the_eyedropper_over_the_base_makes_the_spot_grey_in_the_finished_picture",
        "opening_every_panel_leaves_an_untouched_manual_layer_neutral",
        "masks_cut_for_both_layers_land_in_every_copy_whatever_its_focus",
        "the_portraits_panel_knows_the_people_found_in_the_other_layer",
        "a_fill_is_shown_the_base_layer_and_lands_in_it"], "lib": [
        "all_masks_runs_base_then_manual_in_both_forms"]}),
    # one of c1b-2's edits alone: there the swapped order of the two lists may turn the same test red by itself
    ("c1b-3", "c/mutate_c1b.py", ["3"], {"gui": ["masks_cut_for_both_layers_land_in_every_copy_whatever_its_focus"]}),
    # an_ai_adjust_moves_the_layer_in_focus_... is NOT aimed at here any more: in the stage's run it was red only for
    # the mask selection left over after a layer change (resync_recipe_display), and since 8c4faae the Workshop, which
    # that test runs in, turns a card to its manual layer every frame and clears the selection itself. The rule stays
    # guarded here by a_version_with_the_other_layer_in_focus_..., and the adjust test is aimed at in c2-2.
    ("c2-1", "c/mutate_c2.py", ["1"], {"gui": [
        "a_reverse_fit_lands_under_an_empty_manual_layer_and_is_stored_as_the_card_holds_it",
        "a_version_with_the_other_layer_in_focus_takes_the_mask_selection_with_it",
        "a_two_layer_xmp_opens_on_the_manual_layer_and_imports_like_any_other",
        "a_fits_mask_lines_are_the_same_once_it_lies_underneath",
        "a_fill_is_shown_the_base_layer_and_lands_in_it",
        "no_mask_job_lands_in_another_layer_or_on_another_card"]}),
    ("c2-2", "c/mutate_c2.py", ["2"], {"gui": [
        "a_reverse_fit_lands_under_an_empty_manual_layer_and_is_stored_as_the_card_holds_it",
        "a_slider_moved_after_a_fill_moves_the_filled_area_on_the_canvas",
        "a_fill_is_shown_the_base_layer_and_lands_in_it",
        "a_fill_lands_as_a_layer_on_the_card_it_was_made_on",
        "a_two_layer_xmp_opens_on_the_manual_layer_and_imports_like_any_other",
        "an_ai_adjust_moves_the_layer_in_focus_and_keeps_the_other",
        "no_mask_job_lands_in_another_layer_or_on_another_card"]}),
    # a_fill_lands_as_a_layer_on_... was red here too, aimed at by no comment
    ("c2-3", "c/mutate_c2.py", ["3"], {"gui": [
        "a_reverse_fit_lands_under_an_empty_manual_layer_and_is_stored_as_the_card_holds_it",
        "a_fill_is_shown_the_base_layer_and_lands_in_it",
        "a_two_layer_xmp_opens_on_the_manual_layer_and_imports_like_any_other",
        "no_mask_job_lands_in_another_layer_or_on_another_card"]}),
    ("fix-1", "fix/mutate_fix.py", ["1"], {"gui": [
        "resetting_the_base_leaves_the_manual_layer_in_its_own_frame_and_colour",
        "a_fit_that_changed_nothing_lands_as_one_layer",
        "a_fill_is_shown_the_photo_before_its_lens_blur",
        "the_eyedropper_over_the_base_makes_the_spot_grey_in_the_finished_picture",
        "a_monochrome_profile_turns_the_mixer_black_and_white_too",
        "the_modes_without_a_layer_row_work_on_the_manual_layer",
        "a_range_reference_is_the_picture_before_its_mask_in_its_own_layer",
        "the_portraits_panel_knows_the_people_found_in_the_other_layer",
        "an_unread_develop_is_kept_as_a_version_before_a_save_clears_or_replaces_it",
        "a_stored_card_on_ai_pixels_opens_without_the_cameras_calibration",
        "a_workshop_set_of_no_sharpening_is_what_the_slider_would_write",
        "a_workshop_reset_goes_back_to_the_photo_as_it_opened"]}),
    ("fix-2", "fix/mutate_fix.py", ["2"], {"gui": [
        "resetting_the_base_leaves_the_manual_layer_in_its_own_frame_and_colour",
        "an_unread_develop_is_kept_as_a_version_before_a_save_clears_or_replaces_it",
        "the_layer_row_stands_above_the_first_panel_that_edits_a_layer",
        "the_layer_rows_and_the_lens_ticks_fit_the_column",
        "a_range_reference_is_the_picture_before_its_mask_in_its_own_layer",
        "a_stored_card_on_ai_pixels_opens_without_the_cameras_calibration",
        "a_fit_that_changed_nothing_lands_as_one_layer",
        "a_monochrome_profile_turns_the_mixer_black_and_white_too",
        "the_right_zone_of_the_top_bar_stands_flush_right"]}),
    # the_unsaved_check_and_the_layer_row_... and the_layer_row_stands_on_the_cards_... were red here too, aimed at by
    # no comment of this round. a_fit_that_changed_nothing_... is NOT aimed at here any more: since the second fix pass
    # the Workshop's line about such a fit is chosen before the edited one is reached, and fix2-2 breaks that choice.
    ("fix-3", "fix/mutate_fix.py", ["3"], {"gui": [
        "a_reverse_fit_lands_under_an_empty_manual_layer_and_is_stored_as_the_card_holds_it",
        "a_fill_is_shown_the_base_layer_and_lands_in_it",
        "the_layer_rows_and_the_lens_ticks_fit_the_column",
        "an_unread_develop_is_kept_as_a_version_before_a_save_clears_or_replaces_it"]}),
    ("fix-lib", "fix/mutate_fix.py", ["lib"], {"lib": [
        "a_set_to_zero_is_a_stated_zero",
        "the_detail_stage_leaves_the_raster_of_a_nested_layer",
        "a_region_sweep_leaves_the_raster_of_a_nested_layer"]}),
    # the second fix pass (2026-12-22); red in its own run, layers-tools/logs/f2b-mut*.log
    # (rounds 1 2 3 4 lib1 lib2 on the tip 0a17208). Also red there, aimed at by no comment of the round:
    # a_workshop_save_that_was_refused_... in fix2-1, an_each_says_on_how_many_photos_... in fix2-lib1.
    ("fix2-1", "fix2/mutate_fix2.py", ["1"], {"gui": [
        "a_fit_that_changed_nothing_lands_as_one_layer",
        "an_undo_where_no_layer_row_is_drawn_takes_back_a_change",
        "an_unread_develop_is_kept_as_a_version_before_a_save_clears_or_replaces_it",
        "coming_back_to_an_unread_photo_still_keeps_its_develop",
        "a_set_after_an_undo_in_one_reply_writes_the_manual_layer",
        "a_workshop_set_of_no_sharpening_is_what_the_slider_would_write",
        "normals_sliders_never_move_the_base_layer",
        "a_save_never_deletes_cards_nobody_could_read",
        "export_xmp_says_when_it_would_set_their_adjustments_to_neutral",
        "an_opened_two_layer_card_does_not_promise_a_reset_to_neutral"]}),
    ("fix2-2", "fix2/mutate_fix2.py", ["2"], {"gui": [
        "a_fit_that_changed_nothing_lands_as_one_layer",
        "a_save_never_deletes_cards_nobody_could_read",
        "an_unread_develop_is_kept_as_a_version_before_a_save_clears_or_replaces_it",
        "an_undo_where_no_layer_row_is_drawn_takes_back_a_change",
        "coming_back_to_an_unread_photo_still_keeps_its_develop",
        "an_opened_two_layer_card_does_not_promise_a_reset_to_neutral",
        "normals_sliders_never_move_the_base_layer"]}),
    ("fix2-3", "fix2/mutate_fix2.py", ["3"], {"gui": [
        "a_fit_that_changed_nothing_lands_as_one_layer",
        "an_undo_where_no_layer_row_is_drawn_takes_back_a_change",
        "a_save_never_deletes_cards_nobody_could_read"]}),
    ("fix2-4", "fix2/mutate_fix2.py", ["4"], {"gui": [
        "a_preview_size_change_does_not_forget_that_the_develop_was_unread",
        "a_workshop_save_that_was_refused_does_not_say_saved",
        "a_refused_save_still_says_the_camera_look_was_re_estimated",
        "save_all_forgets_the_unread_develop_of_a_photo_it_saved",
        "an_undo_where_no_layer_row_is_drawn_takes_back_a_change",
        "an_opened_two_layer_card_does_not_promise_a_reset_to_neutral",
        "ws_each_says_on_how_many_photos_the_base_layer_keeps_a_control"]}),
    ("fix2-lib1", "fix2/mutate_fix2.py", ["lib1"], {"lib": [
        "a_turn_on_a_two_layer_card_keeps_and_exports_both_layers",
        "an_each_changes_the_manual_layer_of_a_photo_left_on_its_base",
        "a_set_over_a_base_layer_says_what_the_base_still_applies",
        "a_set_to_zero_is_a_stated_zero",
        "a_saved_develop_nobody_can_read_is_kept_once_byte_for_byte",
        "a_web_save_keeps_a_develop_it_could_not_read_as_a_version",
        "an_export_is_neutral_when_the_base_layer_gives_lightroom_nothing",
        "an_export_that_sets_an_xmps_adjustments_to_neutral_says_so"]}),
    ("fix2-lib2", "fix2/mutate_fix2.py", ["lib2"], {"lib": [
        "an_each_changes_the_manual_layer_of_a_photo_left_on_its_base",
        "a_set_over_a_base_layer_says_what_the_base_still_applies",
        "a_saved_develop_nobody_can_read_is_kept_once_byte_for_byte",
        "a_web_save_keeps_a_develop_it_could_not_read_as_a_version",
        "an_export_is_neutral_when_the_base_layer_gives_lightroom_nothing",
        "an_export_that_sets_an_xmps_adjustments_to_neutral_says_so",
        "an_each_says_on_how_many_photos_the_base_layer_keeps_a_control"]}),
]

# Texts of a stage script known not to occur any more: (script, file, the old text) -> (old, new) aimed
# at the same rule where it lives now, or a sentence saying which round breaks it instead.
KNOWN = {
    ("b/mutate2.py", "src/pipeline.rs", "recipe.all_masks().count();\n    if !recipe.is_noop()"):
        "an import now counts the base layer's masks alone (cea0bf5); b/mutate3.py breaks that the other way round, in b3",
    ("b/mutate2.py", "src/xmp/payload.rs", "for (i, m) in r.all_masks().enumerate() {"):
        ("let manual = form.manual_layer.as_deref().map_or(&[][..], |m| &m.masks);",
         "let manual = form.manual_layer.as_deref().map_or(&[][..], |m| &m.masks[..0]);"),
    # The second fix pass (2026-12-22): the step names what the base layer keeps before it writes, and the session has
    # the manual layer in focus, so the layer to lose is the nested base.
    ("b/mutate2.py", "src/workshop/run.rs", """super::with_values(card, values, raw).context("the controls could not be set")?;
                self.remember();"""):
        ("""super::kept_by_the_base(card, values, raw_card);
                self.remember();""",
         """super::kept_by_the_base(card, values, raw_card);
                let recipe = EditRecipe { base_layer: None, ..recipe };
                self.remember();"""),
    # ...and one question, fills_a_base_layer, says whether there is a look to put underneath, for the fit that landed
    # and for the layer row; one other, draws_layer_row, which modes draw that row.
    ("c/mutate.py", "src/bin/gui/layers.rs", "(fitted && !self.live_develop_is_noop())"):
        ("(fitted && self.live_develop_fills_a_base())", "fitted"),
    ("fix/mutate_fix.py", "src/bin/gui/layers.rs", "(carries || (fitted && !self.live_develop_is_noop()))"):
        ("(carries || (fitted && self.live_develop_fills_a_base()))", "(carries && fitted)"),
    ("fix/mutate_fix.py", "src/bin/gui/actions.rs", "                    if !rep.recipe.is_noop() {\n"):
        ("                    if rep.recipe.fills_a_base_layer() {\n", "                    if rep.recipe.masks.len() < 9000 {\n"),
    ("fix/mutate_fix.py", "src/bin/gui/layers.rs", "if self.busy || !(shell.one_click_sidebar || shell.chat_panel)"):
        ("if self.busy || self.mode.shell().draws_layer_row()", "if self.busy || self.recipe.masks.len() < 9000 || self.mode.shell().draws_layer_row()"),
}

applied, missed, known = [], [], []
script_now = ""


def shown(text):
    return repr(text if len(text) <= 110 else text[:110] + "...")


class File:
    """The stage scripts' `rep.File`, on the clean copy."""

    def __init__(self, rel):
        self.rel, self.p = rel, TREE + rel
        self.t = open(self.p, newline="", encoding="utf-8").read()
        self.crlf = "\r\n" in self.t

    def _put(self, old, new):
        if self.crlf:
            old, new = old.replace("\n", "\r\n"), new.replace("\n", "\r\n")
        n = self.t.count(old)
        if n == 1:
            self.t = self.t.replace(old, new)
        return n

    def rep(self, old, new):
        n = self._put(old, new)
        if n == 1:
            applied.append((self.rel, old))
            return self
        k = KNOWN.get((script_now, self.rel, old))
        if isinstance(k, str):
            known.append((self.rel, old, k))
        elif k is not None and self._put(*k) == 1:
            applied.append((self.rel, k[0]))
            known.append((self.rel, old, "re-aimed at " + shown(k[0])))
        else:
            missed.append((self.rel, old, n))
        return self

    def append(self, new):
        self.t += new.replace("\n", "\r\n") if self.crlf else new
        return self

    def save(self):
        open(self.p, "w", newline="", encoding="utf-8").write(self.t)


def no_new_file(rel, _text):
    raise SystemExit(f"a stage script wants to add {rel}: the restore step (git checkout) would not take it away")


def row(rnd):
    hit = [r for r in ROUNDS if r[0] == rnd]
    assert len(hit) == 1, f"no round {rnd}"
    return hit[0]


def aimed(rnd, kind):
    if rnd == "BASE":
        return sorted({t for r in ROUNDS for t in r[3].get(kind, [])})
    return row(rnd)[3].get(kind, [])


def collect():
    found = [p.replace(chr(92), "/") for p in glob.glob(TOOLS + "*/mutate*.py") + glob.glob(TOOLS + "*/NOTES_*.md")]
    if not found:
        assert os.path.isdir(STAGES), f"no stage script under {TOOLS} and no earlier copy in {STAGES}"
        print(f"{TOOLS} holds none; the copy in {STAGES} is used")
        return
    for p in sorted(found):
        rel = p[len(TOOLS):]
        os.makedirs(os.path.dirname(STAGES + rel), exist_ok=True)
        shutil.copyfile(p, STAGES + rel)
        print("collected", rel)


def table():
    here = sorted(p.replace(chr(92), "/")[len(STAGES):] for p in glob.glob(STAGES + "*/mutate*.py"))
    rows = {r[1] for r in ROUNDS}
    bad = [s for s in here if s not in rows] + [f"{s} (named in ROUNDS, not collected)" for s in sorted(rows) if s not in here]
    # the arguments a script accepts and no round passes: sys.argv[1] == "<n>", or n == "<n>" after n = sys.argv[1], and
    # the round of a last `else:`, which any other argument runs
    for s in here:
        text = open(STAGES + s, encoding="utf-8").read()
        named = sorted(set(re.findall(r'(?:sys\.argv\[1\]|\bn) == "([^"]+)"', text)))
        passed = [r[2] for r in ROUNDS if r[1] == s]
        bad += [f'{s} with argument "{a}"' for a in named if [a] not in passed]
        if named and re.search(r"^else:", text, re.M) and not any(a and a[0] not in named for a in passed):
            bad.append(f"{s} with an argument other than {', '.join(named)} (its last else)")
    for b in bad:
        print("NO ROUND FOR:", b, "- add its row (script, argument, the tests it aims at) to ROUNDS")
    if bad:
        sys.exit(5)
    builds = {k: 1 + sum(k in r[3] for r in ROUNDS) for k in ("lib", "gui")}
    print(f"{len(here)} stage scripts, {len(ROUNDS)} rounds, none without a row; with BASE {sum(builds.values())} builds: "
          f"{builds['lib']} of the library's tests, {builds['gui']} of the window's")


def apply(rnd):
    global script_now
    _name, script_now, args, _tests = row(rnd)
    path = STAGES + script_now
    text = open(path, encoding="utf-8").read()
    assert "autoshade/layers" not in text.replace(chr(92), "/"), f"{script_now} names the lane's own path; it is not run"
    mod = types.ModuleType("rep")
    mod.File, mod.new, mod.ROOT = File, no_new_file, TREE
    sys.modules["rep"] = mod
    sys.argv = [path] + args
    stopped = ""
    try:
        runpy.run_path(path, run_name="__main__")
        if script_now == "a2/mutate.py":      # it carries its own exact-once replacement and writes at the end
            applied.append(("src/render/develop.rs", "the script's own edits, all of them"))
    except AssertionError as e:
        stopped = shown(str(e))
        missed.append((" ".join(args) or script_now, str(e), "not 1"))
    for rel, old, why in known:
        print(f"[{rnd}] WRITTEN FOR EARLIER CODE: {rel}: {shown(old)} -> {why}")
    for rel, old, n in missed:
        print(f"[{rnd}] DOES NOT APPLY: {rel}: {shown(old)} (found {n} times)")
    if stopped:
        print(f"[{rnd}] {script_now} stopped there; none of its edits after that point was tried")
    print(f"[{rnd}] {script_now} {' '.join(args)}: {len(applied)} edits applied, {len(missed)} did not apply")
    sys.exit(3 if not applied else 6 if missed else 0)


def expect(rnd, kind, log):
    text = open(log, encoding="utf-8", errors="replace").read()
    ran = {}
    for m in re.finditer(r"^test (\S+) \.\.\. (ok|FAILED|ignored)", text, re.M):
        ran[m.group(1).split("::")[-1]] = m.group(2)
    built = re.search(r"^running \d+ tests?", text, re.M)
    want = "ok" if rnd == "BASE" else "FAILED"
    word = {"ok": "ok     " if rnd == "BASE" else "GREEN  ", "FAILED": "RED    ", "ignored": "IGNORED", None: "NOT RUN"}
    bad = 0
    for t in aimed(rnd, kind):
        got = ran.get(t)
        print(f"[{rnd} {kind}] " + ("BUILD FAILED" if not built else word[got]) + " " + t)
        bad += got != want
    others = sorted(t for t, r in ran.items() if r == "FAILED" and t not in aimed(rnd, kind))
    if others:
        print(f"[{rnd} {kind}] also red: " + " ".join(others))
    print(f"[{rnd} {kind}] {'as aimed' if not bad else str(bad) + ' NOT AS AIMED'}")
    sys.exit(1 if bad else 0)


cmd = sys.argv[1] if len(sys.argv) > 1 else ""
if cmd == "collect":
    collect()
elif cmd == "table":
    table()
elif cmd == "rounds":
    print(" ".join(r[0] for r in ROUNDS))
elif cmd == "names":
    print(" ".join(aimed(sys.argv[2], sys.argv[3])))
elif cmd == "apply":
    apply(sys.argv[2])
elif cmd == "expect":
    expect(sys.argv[2], sys.argv[3], sys.argv[4])
else:
    print(__doc__)
    sys.exit(2)

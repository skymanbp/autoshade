//! The edit request's text, its strict schema and the reply's validation.

use super::*;
use crate::advisor::look::AreaLook;
use crate::recipe::{EditRecipe, LocalAdjustment, MaskGeometry, MaskRole};

fn look(l: f32) -> AreaLook {
    AreaLook { share: 0.5, l: [l - 20.0, l - 10.0, l, l + 10.0, l + 20.0], centres: [l - 10.0, l, l + 10.0], ab: [[1.0, 2.0], [3.0, 4.0], [5.0, 6.0]] }
}

/// A start a reverse fit and a photographer both worked on: a colour field,
/// a fit zone, a hand-made mask and a few sliders.
fn worked_start() -> EditRecipe {
    let mut r = EditRecipe { exposure_ev: 0.35, contrast: 12.0, ..Default::default() };
    r.hsl.saturation[5] = -20.0;
    r.colour_field = serde_json::from_value(serde_json::json!({})).ok();
    r.masks = vec![
        LocalAdjustment { name: "the sign".into(), saturation: 30.0, mask: MaskGeometry::Radial { top: 0.2, left: 0.4, bottom: 0.5, right: 0.7, feather: 0.4, roundness: 0.0, flipped: false, angle: 0.0, midpoint: 0.5, mask_version: 2 }, ..Default::default() },
        LocalAdjustment { name: "Sky".into(), mask: MaskGeometry::Bitmap { path: "mask-zone-sky-1.png".into() }, role: MaskRole::ZoneSky, exposure_ev: -0.4, ..Default::default() },
    ];
    r
}

/// The system text and the request's own text, as the model reads them.
fn whole(req: &VisionRequest) -> String {
    format!("{}\n\n{}", req.system.as_deref().unwrap_or_default(), req.instruction)
}

fn ask<'a>(controls: &'a str, masks: &'a [String], areas: &'a [(AreaName, AreaLook)]) -> EditAsk<'a> {
    EditAsk {
        modules: &[],
        mask_lines: &[],
        card: None,
        frame_jpeg: b"jpeg",
        adjusting: true,
        areas,
        spans: &[],
        haze: None,
        continued: false,
        footprints: None,
        controls,
        masks,
        direction: Some("darken the sky, make the sign stand out"),
        adherence: DirectionAdherence::new(DirectionAdherence::DEFAULT),
        strength: GradeStrength::new(0.8),
        references: &[],
        shown: &[],
        named: false,
        targets: &[],
        revision: None,
    }
}

/// The request carries the brief, the start's controls in compact form and
/// its measured areas — and NO recipe JSON: what a reverse fit made is one
/// line, "present, kept as is", and its data never goes.
///
/// MUTATION: send the start as `serde_json::to_string(&recipe)` (or list a
/// fit zone as an editable mask) — the no-JSON or the zone assertions go red.
#[test]
fn the_request_carries_the_brief_and_the_controls_and_no_recipe_json() {
    let start = worked_start();
    let (controls, masks) = crate::advisor::controls_text::describe(&start);
    let mask_lines: Vec<String> = crate::advisor::controls_text::describe_masks(&start).into_iter().map(|(_, l)| format!("- {l}")).collect();
    let areas = [(AreaName::Sky, look(70.0)), (AreaName::Ground, look(40.0))];
    let mut a = ask(&controls, &masks, &areas);
    a.mask_lines = &mask_lines;
    let req = edit_request(&a);
    let t = &req.instruction;
    assert!(t.contains("THE BRIEF - the photographer's request for this picture: \"darken the sky, make the sign stand out\""), "{t}");
    assert!(t.contains("- exposure_ev 0.35") && t.contains("- contrast 12") && t.contains("- hsl.saturation.blue -20"), "{t}");
    assert!(t.contains("mask \"the sign\" (radial") && t.contains("saturation 30"), "{t}");
    assert!(t.contains("1 local zone(s) a reverse fit made: present, kept as is"), "{t}");
    assert_eq!(masks, vec!["the sign".to_string()], "a fit zone is never offered for editing");
    for json in ["\"exposure_ev\":", "\"masks\":[", "colour_field", "\"version\"", "mask-zone-sky"] {
        assert!(!t.contains(json), "recipe data leaked ({json}): {t}");
    }
    assert!(t.contains("\"sky\" (50% of the frame)"), "{t}");
    assert!(whole(&req).contains("never on the globals"), "place-bound clauses go on masks: {t}");
    assert!(t.len() < 16 * 1024, "compact: {} bytes", t.len());
    assert_eq!(req.frames.len(), 1);
    assert_eq!(req.schema.as_ref().map(|s| s.0), Some("control_edits"));
}

/// Every object in the reply schema is strict: its `required` names exactly
/// its properties, and it allows nothing else (the strict structured-output
/// mode refuses a schema that is not).
///
/// MUTATION: add a property without requiring it — this goes red.
#[test]
fn the_reply_schema_is_strict_everywhere() {
    fn walk(v: &serde_json::Value, path: &str) {
        if let Some(props) = v.get("properties").and_then(serde_json::Value::as_object) {
            let required: Vec<&str> = v["required"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
            let mut keys: Vec<&str> = props.keys().map(String::as_str).collect();
            let mut req = required.clone();
            keys.sort_unstable();
            req.sort_unstable();
            assert_eq!(keys, req, "{path}");
            assert_eq!(v["additionalProperties"], serde_json::json!(false), "{path}");
            for (k, p) in props {
                walk(p, &format!("{path}.{k}"));
            }
        }
        for key in ["items", "anyOf"] {
            match v.get(key) {
                Some(serde_json::Value::Array(a)) => a.iter().enumerate().for_each(|(i, x)| walk(x, &format!("{path}.{key}[{i}]"))),
                Some(x) => walk(x, &format!("{path}.{key}")),
                None => {}
            }
        }
    }
    walk(&edit_schema(&[]), "reply");
}

/// A reply's usable edits stand while each unusable one is dropped with its
/// reason: an unknown control, a value that is not a number, a change to a
/// mask that does not exist, a mask added without a selection, an expected
/// look for something no edit touched.
///
/// MUTATION: refuse the whole reply on one bad edit — the `unwrap` goes red;
/// keep the unknown control — the global count goes red.
#[test]
fn a_reply_keeps_its_usable_edits_and_drops_the_rest_with_reasons() {
    let text = serde_json::json!({
        "look": "a moody blue hour",
        "guides": [1, 7],
        "global": [{"control": "exposure_ev", "value": -0.4}, {"control": "warp_drive", "value": 3}, {"control": "hsl.saturation.blue", "value": 25}],
        "curves": [{"curve": "tone_curve", "points": [{"input": 0, "output": 10}, {"input": 255, "output": 240}]}],
        "masks": [
            {"op": "add", "name": "far mesas", "mask": {"kind": "linear", "zero_x": 0.5, "zero_y": 0.3, "full_x": 0.5, "full_y": 0.15}, "range": null, "inverted": null,
             "set": [{"control": "temperature", "value": 30}], "curve": null},
            {"op": "change", "name": "nonexistent", "mask": null, "range": null, "inverted": null, "set": [], "curve": null},
            {"op": "add", "name": "no selection", "mask": null, "range": null, "inverted": null, "set": [], "curve": null},
            {"op": "change", "name": "the sign", "mask": null, "range": null, "inverted": null, "set": [{"control": "saturation", "value": 60}], "curve": null}
        ],
        "expect": [
            {"area": "sky", "L": [20, 30, 40, 50, 60], "ab_shadows": [0, -20], "ab_mids": [0, -18], "ab_highlights": [0, -15]},
            {"area": "far mesas", "L": [30, 40, 50, 60, 70], "ab_shadows": [10, 20], "ab_mids": [12, 24], "ab_highlights": [10, 20]},
            {"area": "the moon", "L": [1, 2, 3, 4, 5], "ab_shadows": [0, 0], "ab_mids": [0, 0], "ab_highlights": [0, 0]}
        ],
        "departures": [{"area": "sky", "why": "the reference is a sunset"}]
    })
    .to_string();
    let r = parse_edits(&text, &[AreaName::Sky, AreaName::Ground], &["the sign".to_string()], 2, &[]).unwrap();
    assert_eq!(r.guides, vec![1], "a guide the request did not carry is dropped");
    assert_eq!(r.global.iter().map(|s| s.control.as_str()).collect::<Vec<_>>(), vec!["exposure_ev", "hsl.saturation.blue"]);
    assert_eq!(r.curves.len(), 1);
    assert_eq!(r.masks.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), vec!["far mesas", "the sign"]);
    assert_eq!(r.expect.iter().map(|e| e.area.as_str()).collect::<Vec<_>>(), vec!["sky", "far mesas"]);
    assert_eq!(r.departures.len(), 1);
    let dropped: Vec<&str> = r.dropped.iter().map(|(w, _)| w.as_str()).collect();
    for d in ["warp_drive", "mask \"nonexistent\"", "mask \"no selection\"", "the expected look of \"the moon\""] {
        assert!(dropped.contains(&d), "{d} not dropped: {:?}", r.dropped);
    }
    assert!(parse_edits(r#"{"look":"x","global":"no"}"#, &[], &[], 0, &[]).is_err(), "a part that is not a list refuses");
}

/// With references, the request carries each one's words AND measured
/// numbers, and the targets the strength mixes from them, as the expected
/// look of those areas; a departure must be named.
///
/// MUTATION: drop the targets paragraph (or the numbers) — this goes red.
#[test]
fn the_references_ride_as_words_numbers_and_targets() {
    let (controls, masks) = crate::advisor::controls_text::describe(&EditRecipe::default());
    let areas = [(AreaName::Sky, look(70.0))];
    let ref_areas = [(AreaName::Sky, look(50.0))];
    let refs = [ReferenceLine { number: 1, phrases: Some("deep teal dusk"), areas: Some(&ref_areas) }];
    let targets = [(AreaName::Sky, AreaStatement { l: [40.0, 50.0, 60.0, 70.0, 80.0], ab: [[0.0, -10.0]; 3] })];
    let mut a = ask(&controls, &masks, &areas);
    a.direction = None;
    a.adjusting = false;
    a.references = &refs;
    a.targets = &targets;
    let t = edit_request(&a).instruction;
    assert!(t.contains("THE BRIEF - this photographer's own look"), "{t}");
    assert!(t.contains("photograph 1: deep teal dusk") && t.contains("L* at the 2/25/50/75/98% tonal anchors [30.0, 40.0, 50.0, 60.0, 70.0]"), "{t}");
    assert!(t.contains("THE REFERENCES' TARGETS") && t.contains("\"sky\": L* [40.0, 50.0, 60.0, 70.0, 80.0]"), "{t}");
    assert!(t.contains("\"departures\" with the reason"), "{t}");
}

/// The revision round carries the first edits as applied, the reading of how
/// far they went, the critique and the hint, and the first result as its last
/// image.
///
/// Each part stands on a labelled line of its own: the edits as applied,
/// what the reviewer found, what is missing, where each look stands, and
/// the hint part the engine could not keep with why. The revision continues
/// from the first result: IMAGE 1 is that result, so no other image rides
/// it, and it asks only for what changes that state.
///
/// MUTATION: drop the reading from the revision — this goes red; run the
/// parts back into one paragraph — the labelled-line assertions go red; push
/// the first result as a second image, or ask for the edits again — the
/// frame count or the closing-line assertions go red.
#[test]
fn the_revision_continues_from_the_first_result_with_the_reading_and_the_hint() {
    let (controls, masks) = crate::advisor::controls_text::describe(&EditRecipe { exposure_ev: -0.4, ..EditRecipe::default() });
    let areas = [(AreaName::Frame, look(50.0))];
    let mut a = ask(&controls, &masks, &areas);
    a.continued = true;
    let held = [crate::advisor::HintPart { area: "brick".into(), point: 7, way: crate::advisor::HintWay::Hold }];
    a.revision = Some(EditRevision {
        discarded: None,
        progress: "frame: 45% of the way to its stated look",
        critique: "the sky is not dark enough",
        hint: Some("much deeper blue in the sky"),
        parts: &held,
    });
    let req = edit_request(&a);
    let t = &req.instruction;
    assert!(t.starts_with("THE START - IMAGE 1 is the photograph AS YOUR EDITS LEFT IT"), "{t}");
    assert!(t.contains("REVISION.") && t.contains("exposure_ev -0.40") && t.contains("45% of the way"), "{t}");
    for label in ["\n- What the reviewer found: \"the sky", "\n- What is missing: \"much deeper", "\n- Where each look you stated stands", "\n- What the engine could not keep: the reviewer asked the "] {
        assert!(t.contains(label), "{label:?} on a line of its own: {t}");
    }
    assert!(!t.contains("The edits as applied") && !t.contains("Answer the edits again"), "{t}");
    assert!(t.contains("Answer ONLY the edits that change the picture as it is NOW") && t.contains("leave alone what the reviewer did not name"), "{t}");
    // MUTATION (round 25): drop a kind of finding from the closing line —
    // its assertion goes red.
    assert!(t.contains("where a clause is UNDER-DONE, take it further"), "{t}");
    assert!(t.contains("where a clause is OVER-DONE, bring that point back toward the photograph before your edits by about what the reviewer says"), "{t}");
    assert!(t.contains("where an edit SPILLS onto something the request does not name, tighten that mask's selection"), "{t}");
    assert!(t.contains("\"brick\" kept as it was. Why: "), "{t}");
    assert!(t.contains("much deeper blue in the sky") && t.contains("darken the sky, make the sign stand out"), "{t}");
    assert_eq!(req.frames.len(), 1, "IMAGE 1 is the first result; no other image");
}

/// The live runs' lessons ride the request: each area's span (so the model
/// sees that a "subject" reaches the ground), what an `ai object` point
/// selects, that a range reads the edited picture and `exclude` keeps a mask
/// off the sky, the scale of the numbers with the chroma a named colour
/// needs at this strength, and — without references — an empty departures
/// list.
///
/// MUTATION: drop the scale paragraph (or the spans) — this goes red.
#[test]
fn the_request_tells_the_scale_the_spans_and_how_selections_behave() {
    let (controls, masks) = crate::advisor::controls_text::describe(&EditRecipe::default());
    let areas = [(AreaName::Sky, look(70.0)), (AreaName::Subject, look(40.0))];
    let spans = [Some([0.0, 0.0, 1.0, 0.4]), Some([0.52, 0.05, 0.83, 1.0])];
    let mut a = ask(&controls, &masks, &areas);
    a.spans = &spans;
    let t = whole(&edit_request(&a));
    assert!(t.contains("it spans x 0.52-0.83, y 0.05-1.00 of the frame"), "{t}");
    assert!(t.contains("keeps the body under the first point") && t.contains("more points across it in \"also\"") && t.contains("clouds ARE its highlights") && t.contains("EXACTLY the area \"subject\""), "{t}");
    assert!(t.contains("exclude the sky") && t.contains("AS YOUR OTHER EDITS LEAVE IT"), "{t}");
    assert!(t.contains("paints a flat patch") && t.contains("reads as a cut-out"), "{t}");
    assert!(t.contains("THE SCALE OF THE NUMBERS") && t.contains("a strong colour (chroma 28 or more)"), "strength 0.8 is committed: {t}");
    assert!(t.contains("there are no references' targets to depart from"), "{t}");
    let schema = edit_schema(&[]).to_string();
    assert!(schema.contains("\"exclude\""), "{schema}");
}

/// The role and the standing rules are the request's SYSTEM text, the same
/// for every edit request; the request's own text is laid out in titled
/// sections, the state before what to answer. Every provider sends the same
/// two texts: the Responses `instructions`, a Chat system message, the claude
/// CLI's `--system-prompt-file` (the edit call's argv still fits cmd.exe's
/// 8191-character line, which a `claude.cmd` shim runs through).
///
/// MUTATION: drop the system text from the Chat body (or pass it on the
/// CLI's argv) — the provider assertions go red; put the answer line before the
/// state — the order assertion goes red.
#[test]
fn every_provider_sends_the_same_system_and_request_text() {
    let (controls, masks) = crate::advisor::controls_text::describe(&worked_start());
    let areas = [(AreaName::Sky, look(70.0)), (AreaName::Ground, look(40.0))];
    let req = edit_request(&ask(&controls, &masks, &areas));
    let mut other = ask(&controls, &masks, &areas);
    other.direction = None;
    other.adjusting = false;
    let system = req.system.clone().expect("an edit request has a system text");
    assert_eq!(edit_request(&other).system.as_deref(), Some(system.as_str()), "the same for every edit request");
    assert!(system.starts_with("You are a master photo finisher") && system.contains("MASKS\n") && !system.contains("darken the sky"), "{system}");
    let t = &req.instruction;
    let at = |s: &str| t.find(s).unwrap_or_else(|| panic!("{s} missing: {t}"));
    assert!(at("THE START") < at("THE BRIEF") && at("THE BRIEF") < at("THE STATE NOW") && at("THE STATE NOW") < at("THE SCALE") && at("THE SCALE") < at("WHAT TO ANSWER"), "{t}");
    let responses = crate::advisor::vision_body(crate::advisor::SseFamily::Responses, "m", &req);
    assert_eq!(responses["instructions"].as_str(), Some(system.as_str()));
    assert_eq!(responses["input"][0]["content"][0]["text"].as_str(), Some(t.as_str()));
    let chat = crate::advisor::vision_body(crate::advisor::SseFamily::Chat, "m", &req);
    assert_eq!((chat["messages"][0]["role"].as_str(), chat["messages"][0]["content"].as_str()), (Some("system"), Some(system.as_str())));
    assert_eq!(chat["messages"][1]["content"][0]["text"].as_str(), Some(t.as_str()));
    let cli = crate::advisor::claude::ClaudeProvider::new(&crate::pipeline::advise_test_cfg("http://127.0.0.1:1"));
    let file = crate::advisor::claude::ClaudeProvider::system_file(&req).unwrap().expect("a file for the system text");
    let cmd = cli.vision_command(&req, Some("medium"), Some(&file));
    let args: Vec<String> = cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
    let i = args.iter().position(|a| a == "--system-prompt-file").expect("the CLI is given the system text");
    assert_eq!(std::fs::read_to_string(&args[i + 1]).unwrap(), system);
    let _ = std::fs::remove_file(&file);
    assert!(!args.iter().any(|a| a == &system), "the system text is not on argv");
    let argv: usize = args.iter().map(|a| a.len() + 3).sum();
    assert!(argv < 8_191, "the edit call's argv ({argv} bytes) must fit cmd.exe's line, for a claude.cmd shim");
}

/// Each control the model may set goes with its one-line purpose from the
/// catalogue; the long tail (vignette and grain, calibration, the black and
/// white mix) is grouped, each control still named, without the repeated
/// "neutral null = no opinion" wording.
///
/// MUTATION: send name and range only — the purpose assertions go red; drop
/// a long-tail group — its controls go unnamed and the naming assertion goes
/// red.
#[test]
fn each_control_goes_with_its_purpose() {
    let system = words::system_text();
    for n in GLOBAL_SLIDERS.iter().chain(MASK_SLIDERS) {
        assert!(system.contains(n), "{n} is not named: {system}");
    }
    let exposure = crate::advisor::catalogue::global_control("exposure_ev").unwrap();
    assert!(system.contains(&format!("exposure_ev ({}): {}", exposure.spec(), exposure.purpose)), "{system}");
    let temperature = crate::advisor::catalogue::LOCAL_CONTROLS.iter().find(|c| c.name == "temperature").unwrap();
    assert!(system.contains(temperature.purpose), "{system}");
    assert!(!system.contains("no opinion"), "{system}");
    // MUTATION: state noise_reduction for a "this region is noisy" request
    // only — the general fact it exists for is lost and this goes red.
    assert!(system.contains("noise_reduction (0..100, neutral 0): local luminance noise reduction — a strong lift of a dark region lifts its grain with it, and this smooths that grain"), "{system}");
}

/// The system text says how the engine uses the reply, as it does: it doses
/// the controls the model set within the knobs' bounds; it brings its own
/// tools into a mask the model adds or changes and the globals' tone-region
/// controls; a stated number its own edits push the other way leaves alone.
/// It no longer says an unmentioned control stays as it is.
///
/// MUTATION: restore "Every control you do not mention stays exactly as it
/// is" — the first assertion goes red; list a tool the engine does not bring
/// — the tool assertions go red.
#[test]
fn the_system_text_says_how_the_reply_is_used() {
    let s = words::system_text();
    assert!(!s.contains("stays exactly as it is"), "{s}");
    // MUTATION: say the change is scaled up or down again — this goes red.
    assert!(s.contains("kept as you gave it or scaled up, from 1 to 4 times") && s.contains("never scaled down to meet a number"), "{s}");
    // MUTATION (round 23): tell the model to leave controls free for the
    // engine again, or drop the "past it" case's owner — these go red.
    assert!(!s.contains("leave the rest free") && !s.contains("leaves the engine nothing"), "{s}");
    assert!(s.contains("Set every control your intent needs, at the strength you mean") && s.contains("it does not make the edit for you"), "{s}");
    assert!(s.contains("the check names it where the picture shows the brief over-done or a defect, and pulling it back is then yours to do in the revision"), "{s}");
    assert!(s.contains("any of exposure_ev, contrast, highlights, shadows, whites, blacks, saturation, temperature, tint and the Color swatch you did not set"), "{s}");
    assert!(s.contains("on the globals, contrast, highlights, shadows, whites and blacks where the start leaves them"), "{s}");
    assert!(s.contains("that number alone") && s.contains("RESPONSE CARD"), "{s}");
    // MUTATION: say a control left unset is untouched again (against the
    // paragraph above it) — this goes red.
    assert!(!s.contains("left unset is untouched") && s.contains("A control you leave unset keeps its value, except the ones the engine may bring in as said above."), "{s}");
}

/// The system text says what the engine does with a number stated as it is
/// now (round 22, rule 3, `edit::against_own`): the editor's own edits for its
/// region moving it a visible step drop it, the controls standing; otherwise
/// the engine holds it against what it adds. "Held against drift" alone said
/// the engine held it whatever the editor's own edits did.
///
/// MUTATION: restore "A number you state as it is now is held against
/// drift." — this goes red.
#[test]
fn a_number_stated_as_it_is_now_is_dropped_when_its_own_edits_move_it() {
    let s = words::system_text();
    assert!(!s.contains("is held against drift"), "{s}");
    assert!(
        s.contains("A number you state as it is now counts too: where your own edits for its region move it by one visible step or more it is dropped and your controls stand; otherwise the engine holds it there against what it adds."),
        "{s}"
    );
}

/// The colour mixer's line says its reach: a band moves everywhere that
/// colour is in the frame, so a clause bound to a place takes a mask (two
/// round-23 adjusts answered a request about the sky partly with the blue
/// band, which moved every blue in the frame).
///
/// MUTATION: restore "the rest of the colours untouched." alone — this goes
/// red.
#[test]
fn the_colour_mixer_line_says_it_moves_that_colour_everywhere() {
    let s = words::system_text();
    assert!(
        s.contains("one colour band's hue, saturation or lightness, everywhere that colour is in the frame, the rest of the colours untouched - a clause bound to a place takes a mask."),
        "{s}"
    );
}

/// A round after one judged no better is told what that attempt changed
/// and the reviewer's reason, so it tries another way; a reply's edits read
/// in a few words.
///
/// MUTATION: leave the thrown-away attempt out of the request — this goes
/// red.
#[test]
fn a_thrown_away_attempt_is_told_to_the_next_round() {
    let (controls, masks) = crate::advisor::controls_text::describe(&EditRecipe::default());
    let areas = [(AreaName::Frame, look(50.0))];
    let mut a = ask(&controls, &masks, &areas);
    a.continued = true;
    let r = parse_edits(
        r#"{"look":"x","global":[{"control":"saturation","value":30}],"masks":[{"op":"add","name":"sea","mask":{"kind":"ai","what":"sky"},"set":[{"control":"tint","value":-20}]}]}"#,
        &[],
        &[],
        0,
        &[],
    )
    .unwrap();
    let words = reply_words(&r);
    assert_eq!(words, "the globals saturation 30; mask \"sea\" added: tint -20");
    a.revision = Some(EditRevision {
        discarded: Some(Discarded { edits: &words, why: "the sea went greener, not more turquoise" }),
        progress: "frame: on target",
        critique: "c",
        hint: None,
        parts: &[],
    });
    let t = edit_request(&a).instruction;
    assert!(t.contains("
- Your last attempt was judged no better than this develop and was thrown away; IMAGE 1 is still the best develop so far. That attempt changed: the globals saturation 30; mask \"sea\" added: tint -20. Why it was no better: \"the sea went greener, not more turquoise\""), "{t}");
}

/// The editor is told the reviewer's rule in the same words: a clause's
/// own size words set how far it goes (both ways), the small-size floor
/// stands and going far past it is not what was asked; an adjust also
/// keeps what the request does not name. The bold default stays: an
/// instruction is still to be carried out decisively.
///
/// MUTATION: drop the size sentence from the brief — the first assertion
/// goes red; give an analysis the scope sentence — the analysis assertion
/// goes red; drop the ceiling from the scale — the scale assertion goes red.
#[test]
fn the_editor_hears_the_size_and_scope_rule_in_the_reviewers_words() {
    let adherence = DirectionAdherence::new(DirectionAdherence::DEFAULT);
    let analysis = brief_paragraph("warm the brick a bit", adherence, false);
    let adjust = brief_paragraph("warm the brick a bit", adherence, true);
    assert!(analysis.contains(SIZE_WORDS) && adjust.contains(SIZE_WORDS), "{analysis}");
    assert!(!analysis.contains(SCOPE_WORDS), "a develop may move the whole frame: {analysis}");
    assert!(adjust.contains(SCOPE_WORDS), "{adjust}");
    for b in [&analysis, &adjust] {
        assert!(b.contains("move them decisively"), "the bold default stays: {b}");
        assert!(b.contains("Do not water it down toward a neutral or generic finish"), "{b}");
    }
    let s = words::scale(GradeStrength::new(0.8));
    assert!(s.contains("a change of 6 or more in L*, or 8 or more in a* or b*"), "the floor stands: {s}");
    assert!(s.contains("and still a small one: carried far past that, it is no longer what was asked"), "{s}");
}

/// An `ai object` with `also` points goes to the segmenter as one prompt:
/// the points ride as the object's gesture dabs after its first point.
///
/// MUTATION: ignore `also` — the gesture stays empty and this goes red.
#[test]
fn an_objects_also_points_become_its_segmenter_prompt() {
    let mut v = serde_json::json!({"masks": [{"mask": {"kind": "ai", "what": "object", "ref_x": 0.58, "ref_y": 0.25, "also": [[0.52, 0.12], [0.86, 0.18], [0.85, 0.55]]}}]});
    assert!(crate::advisor::expand_ai_selection(&mut v).is_empty());
    let g = &v["masks"][0]["mask"];
    assert_eq!(g["kind"], "ai_mask");
    assert_eq!(g["gesture"][0]["dabs"], "d 0.5200 0.1200\nd 0.8600 0.1800\nd 0.8500 0.5500");
    let geom: crate::recipe::MaskGeometry = serde_json::from_value(g.clone()).expect("the engine's own selection");
    let crate::recipe::MaskGeometry::AiMask { gesture, .. } = geom else { panic!("an ai selection") };
    assert_eq!(gesture.len(), 1);
}

/// A colour range written in 0..255 reaches the recipe on its 0..1 scale;
/// one already in 0..1 is kept. Clamped instead, every channel read 1 and
/// the range selected white (the sign's letters and the clouds behind it).
///
/// MUTATION: drop `colour_on_unit_scale` from `parse_edits` — the first
/// range keeps r 160 and this goes red.
#[test]
fn a_colour_range_in_0_255_is_read_on_the_unit_scale() {
    let mask = |name: &str, r: f64, g: f64, b: f64| {
        serde_json::json!({"op": "add", "name": name, "mask": {"kind": "linear", "zero_x": 0.5, "zero_y": 0.3, "full_x": 0.5, "full_y": 0.15},
            "range": {"kind": "color", "r": r, "g": g, "b": b, "amount": 0.5, "px": 0.5, "py": 0.2}, "inverted": null, "set": [], "curve": null})
    };
    let text = serde_json::json!({"look": "x", "masks": [mask("bytes", 160.0, 100.0, 95.0), mask("unit", 0.62, 0.43, 0.41)]}).to_string();
    let r = parse_edits(&text, &[], &[], 0, &[]).unwrap();
    let rgb = |i: usize| ["r", "g", "b"].map(|k| r.masks[i].range.as_ref().unwrap()[k].as_f64().unwrap());
    let close = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6);
    assert!(close(rgb(0), [160.0 / 255.0, 100.0 / 255.0, 95.0 / 255.0]), "{:?}", rgb(0));
    assert!(close(rgb(1), [0.62, 0.43, 0.41]), "{:?}", rgb(1));
}

/// A mask's expected look is a CHANGE from its measured start (negative L*
/// changes and all); an area's stays absolute and is held to 0..100.
///
/// MUTATION: parse every expected look with `statement_of` — the mask's
/// dL -6 is refused as an L* outside 0..100 and this goes red.
#[test]
fn a_masks_look_is_a_change_and_an_areas_absolute() {
    let text = serde_json::json!({"look": "x", "masks": [
        {"op": "add", "name": "far mesas", "mask": {"kind": "linear", "zero_x": 0.5, "zero_y": 0.3, "full_x": 0.5, "full_y": 0.15}, "range": null, "inverted": null, "set": [{"control": "temperature", "value": 30}], "curve": null}
    ], "expect": [
        {"area": "far mesas", "L": [-6, 0, 4, 6, 8], "ab_shadows": [2, 6], "ab_mids": [3, 10], "ab_highlights": [2, 8]},
        {"area": "sky", "L": [20, 30, 40, 50, 60], "ab_shadows": [0, -10], "ab_mids": [0, -15], "ab_highlights": [0, -8]}
    ]})
    .to_string();
    let r = parse_edits(&text, &[AreaName::Sky], &[], 0, &[]).unwrap();
    let mesas = r.expect.iter().find(|e| e.area == "far mesas").expect("the mask's look");
    assert!(mesas.change && mesas.look.l[0] == -6.0 && mesas.look.ab[1] == [3.0, 10.0], "{mesas:?}");
    let sky = r.expect.iter().find(|e| e.area == "sky").expect("the area's look");
    assert!(!sky.change && sky.look.l[4] == 60.0);
}

/// FNV-1a over the whole request as it goes out: the system text, the
/// instruction, every frame and the schema.
fn request_print(req: &VisionRequest) -> (usize, u64) {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(req.system.as_deref().unwrap_or_default().as_bytes());
    bytes.extend_from_slice(req.instruction.as_bytes());
    for f in &req.frames {
        bytes.extend_from_slice(f.b64.as_bytes());
        bytes.extend_from_slice(f.detail.as_bytes());
    }
    if let Some((name, schema)) = &req.schema {
        bytes.extend_from_slice(name.as_bytes());
        bytes.extend_from_slice(schema.to_string().as_bytes());
    }
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3));
    (bytes.len(), hash)
}

/// The edit request without references, and with the library's references
/// shown as pictures, is the request as it stood before references could be
/// named: the prints were taken of these two requests on that code.
///
/// MUTATION: change any sentence of the request outside the named
/// branches — one of the prints moves.
#[test]
fn requests_without_named_references_are_as_they_were() {
    let (controls, masks) = crate::advisor::controls_text::describe(&EditRecipe::default());
    let areas = [(AreaName::Sky, look(70.0)), (AreaName::Ground, look(40.0))];
    let plain = edit_request(&ask(&controls, &masks, &areas));
    let ref_areas = [(AreaName::Sky, look(50.0))];
    let refs = [ReferenceLine { number: 1, phrases: Some("deep teal dusk"), areas: Some(&ref_areas) }, ReferenceLine { number: 2, phrases: None, areas: None }];
    let shown = [ShownReference { number: 1, jpeg: b"ref one" }, ShownReference { number: 2, jpeg: b"ref two" }];
    let targets = [(AreaName::Sky, AreaStatement { l: [40.0, 50.0, 60.0, 70.0, 80.0], ab: [[0.0, -10.0]; 3] })];
    let mut a = ask(&controls, &masks, &areas);
    a.references = &refs;
    a.shown = &shown;
    a.targets = &targets;
    let library = edit_request(&a);
    assert_eq!(library.frames.len(), 3);
    assert_eq!((request_print(&plain), request_print(&library)), ((21593, 12658833293236303009), (23186, 11760290203984473926)), "the prints");
}

/// A plug-in's slider reaches the photo from the AI's answer when the
/// plug-in is on, and is no control when it is off; a photo without one is
/// asked word for word what it always was. Catches: a slider offered and then
/// dropped, an off plug-in moved, or the plain request changed.
#[test]
fn a_plug_in_that_is_on_is_a_control_of_the_edit() {
    use crate::custom::applied::Applied;
    let mut start = EditRecipe { modules: vec![Applied::new(crate::custom::tests::glow("glow"))], ..Default::default() };
    let plain = ask("controls", &[], &[]);
    let with = EditAsk { modules: &start.modules, ..plain };
    let (without, asked) = (whole(&edit_request(&plain)), whole(&edit_request(&with)));
    assert!(!without.contains("PLUG-INS") && asked.contains("module.glow.strength"));
    assert!(edit_schema(&start.modules).to_string().contains("module.glow.strength"));
    let reply = r#"{"look":"x","global":[{"control":"module.glow.strength","value":0.9}]}"#;
    let parsed = parse_edits_with(reply, &[], &[], &start.modules, 0, &[]).unwrap();
    let applied = crate::pipeline::edit_apply::apply(&start, &parsed).unwrap();
    let got = applied.dosed(&applied.initial()).unwrap();
    assert!((got.modules[0].values[0] - 0.9).abs() < 1e-6, "{:?} {:?}", got.modules, applied.dropped);
    start.modules[0].on = false;
    let parsed = parse_edits_with(reply, &[], &[], &start.modules, 0, &[]).unwrap();
    assert!(parsed.global.is_empty() && parsed.dropped.len() == 1);
}

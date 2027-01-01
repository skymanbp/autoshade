//! Zero-dependency i18n for the native GUI (English skeleton · Chinese overlay).
//!
//! English is the SKELETON: every user-facing string literal in the GUI
//! modules (`src/bin/gui/*`) is
//! passed to [`tr`] AS its English text, which doubles as the lookup key.
//! [`Lang::En`] returns that key verbatim (no table walk); [`Lang::Zh`] looks it
//! up in the single [`ZH_ENTRIES`] catalogue and FALLS BACK to the English key
//! when a translation is missing — so an un-translated string renders in English
//! rather than blank. That is the whole mechanism: no external crate, no
//! codegen, one catalogue to maintain (the project's "language version control").
//!
//! Runtime interpolation ([`trf`]): Rust's `format!` requires a compile-time
//! literal format string, so a *translated* (runtime) string can't be handed to
//! it. Instead callers pass named placeholders (`{name}`) plus their
//! substitutions and `trf` does a plain string replace — identical behaviour in
//! English and Chinese, and the placeholder order is free to differ per language.
//!
//! This file is a PRIVATE submodule of the GUI binary (`mod i18n;` in its
//! root), not a binary itself —
//! see `autobins = false` in Cargo.toml for why that distinction matters.

use std::collections::HashMap;
use std::sync::OnceLock;

/// The UI language. `En` is both the default and the skeleton (see module docs).
/// Persisted in `Prefs` (eframe storage); a save from an older build that
/// predates this field decodes to `En` via `#[serde(default)]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Lang {
    #[default]
    En,
    Zh,
}

impl Lang {
    /// Native display name for the language picker (never translated).
    pub fn label(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Zh => "中文",
        }
    }
}

/// Translate a skeleton (English) string. `En` returns it verbatim; `Zh` looks
/// it up in [`ZH_ENTRIES`], falling back to the English key when untranslated.
pub fn tr(lang: Lang, en: &'static str) -> &'static str {
    let s = match lang {
        Lang::En => en,
        Lang::Zh => zh_map().get(en).copied().unwrap_or(en),
    };
    platform_modifier(s)
}

/// Say the modifier key this platform's users actually press.
///
/// The BINDINGS are already right: every shortcut is
/// `egui::Modifiers::COMMAND`, which egui maps to Command on a Mac and Ctrl
/// everywhere else (`app.rs` names `Modifiers::CTRL` nowhere at all). Only the
/// hint strings still said "Ctrl+", so on a Mac the app named a key its own
/// bindings do not listen for.
///
/// Rewritten HERE and not in the ~50 literals, and that is the point: those
/// literals are the i18n KEYS. Editing them means editing the Chinese
/// catalogue's keys in the same breath and re-proving the two still line up —
/// for a change no Windows user is meant to see. Off macOS this is the
/// identity function by `cfg`, not by branch, so those strings are the same
/// bytes they have always been.
///
/// "Cmd+" rather than ⌘, deliberately: the embedded font subsets are generated
/// from the catalogue (`scripts/subset_gui_fonts.py`), U+2318 appears nowhere
/// in it, and the runtime face that would supply it is the system CJK font —
/// the one most at risk of being refused by the per-face byte budget. A glyph
/// that renders as a box would be worse than the word.
#[cfg(not(target_os = "macos"))]
fn platform_modifier(s: &'static str) -> &'static str {
    s
}

/// Interned, because [`tr`] returns `&'static str` and a rewrite has to
/// outlive the call. Bounded by the number of DISTINCT strings that mention
/// the modifier — the English keys plus their translations — each rewritten
/// and leaked at most once, holding memory the literal would have held anyway.
#[cfg(target_os = "macos")]
fn platform_modifier(s: &'static str) -> &'static str {
    if !s.contains("Ctrl+") {
        return s;
    }
    static CACHE: OnceLock<std::sync::Mutex<HashMap<&'static str, &'static str>>> =
        OnceLock::new();
    let mut cache =
        CACHE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    *cache
        .entry(s)
        .or_insert_with(|| Box::leak(s.replace("Ctrl+", "Cmd+").into_boxed_str()))
}

/// Translate + interpolate. `args` are `(name, value)` pairs; each `{name}`
/// placeholder in the (possibly translated) string is replaced by `value`.
/// Used for every string that was a `format!(…)` before i18n: `format!` needs a
/// compile-time literal, so a translated string is filled by plain replacement.
/// A placeholder a translation happens to drop is simply left as-is (visible),
/// never a panic.
/// An argument VALUE that is a word, not a measurement, renders in the session
/// language too.
///
/// [`trf`] copies argument values verbatim, which is right for a number, a path
/// or a model's own prose — and wrong for the handful of args whose value is an
/// enumerated English phrase the engine chose from a fixed set
/// (`rationale::values`). Those were the one untranslated fragment inside an
/// otherwise translated sentence: the zh Fit panel read
/// 「高强度拟合显示 luma ranges 中…」.
///
/// A MECHANISM, not a special case: every argument of every note passes
/// through here, and the registry is `rationale::values::ALL`, which the i18n
/// audit extracts — so a new enumerated value that has no zh row fails the
/// gate instead of appearing in English.
///
/// The match is on the WHOLE value, never on a substring: anything not in the
/// registry is returned untouched, so a measurement, a path, or a model's prose
/// that merely mentions one of these phrases can never be rewritten by a
/// catalogue lookup.
fn tr_value(lang: Lang, value: &str) -> &str {
    match autoshade::rationale::values::ALL.iter().find(|v| **v == value) {
        Some(enumerated) => tr(lang, enumerated),
        None => value,
    }
}

pub fn trf(lang: Lang, en: &'static str, args: &[(&str, &str)]) -> String {
    // ONE pass over the TEMPLATE, never over inserted values: the old
    // sequential replace rescanned everything already substituted, so a value
    // that happened to contain placeholder syntax — a directory literally
    // named `{count}`, an OS error quoting a braced path — was reinterpreted
    // as markup by the next argument's pass and silently rewritten.
    let template = tr(lang, en);
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open..];
        match after.find('}') {
            Some(close) => {
                let name = &after[1..close];
                match args.iter().find(|(n, _)| *n == name) {
                    Some((_, value)) => out.push_str(tr_value(lang, value)),
                    // A placeholder a translation drops (or a caller does not
                    // supply) stays visible as-is — the existing contract.
                    None => out.push_str(&after[..=close]),
                }
                rest = &after[close + 1..];
            }
            None => {
                out.push_str(after);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// A plug-in's own words as shown: those of one that comes with the app have
/// their entry in [`ZH_ENTRIES`]; any others are the photographer's, as they
/// wrote them.
pub fn plugin_word(lang: Lang, s: &str) -> &str {
    match lang {
        Lang::En => s,
        Lang::Zh => zh_map().get(s).copied().unwrap_or(s),
    }
}

/// Lazily materialise the English→Chinese lookup from the flat [`ZH_ENTRIES`]
/// slice (built once, on the first `Zh` translation).
fn zh_map() -> &'static HashMap<&'static str, &'static str> {
    static ZH: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    ZH.get_or_init(|| ZH_ENTRIES.iter().copied().collect())
}

/// THE single translation catalogue — "language version control" lives here.
/// English skeleton key → Chinese value, grouped by UI region. Add a pair when a
/// new English string is introduced; a key with no pair falls back to English.
/// Keys MUST match the English literal at the `tr`/`trf` call site byte-for-byte
/// (placeholders included), or the lookup silently misses.
#[rustfmt::skip]
static ZH_ENTRIES: &[(&str, &str)] = &[
    ("AI denoise strength for RAW files was reset to {new}% (was {a}% in Detail, {b}% in Export). The new default looks like Lightroom's Denoise at 50; higher removes more luminance grain, any positive strength keeps the colour clean, and 0% leaves the input untouched", "RAW 的 AI 降噪强度已重置为 {new}%（原：细节 {a}%、导出 {b}%）。新默认值接近 Lightroom 降噪 50 的效果；调高去除更多亮度颗粒，任何正强度均保留干净的颜色，0% 则保持原片不变"),
    (" [direction adherence tier: {tier}]", " [方向遵循档位：{tier}]"),
    (" White balance withheld: it would paint hues the target does not contain.", " 白平衡已保留：目标没有这些色相。"),
    (" White balance was clamped into the strength budget (gain ratio {from} to {to}, rotated share {rotated_share} over {coverage} of the frame); the requested cast exceeded the honest range.", " 白平衡已限制在强度预算内（增益比 {from} 至 {to}，色相旋转份额 {rotated_share}，覆盖画面 {coverage}）；请求色偏超出范围。"),
    (" White balance withheld: rotated share {rotated_share} over {coverage} of the frame exceeded the strength budget.", " 白平衡已保留：色相旋转份额 {rotated_share}（覆盖画面 {coverage}）超出强度预算。"),
    (" White balance search reached the {k} K domain bound; the requested colour temperature may lie beyond the fitted range.", " 白平衡达到 {k} K 的域边界；请求的色温可能超出拟合范围。"),
    (" White balance was scaled into the strength budget (gain ratio {from} to {to}); the requested cast exceeded the honest range.", " 白平衡已按强度预算缩放（增益比 {from} 至 {to}）；请求色偏超出范围。"),
    (" The {class} the stages proposed moved a value range against its own evidence, so they were re-estimated from the cells' own asks and entered the joint solve at {lambda} of that estimate.", " 各环节提出的{class}把某个取值范围推向了与其自身证据相反的方向，因此按各格子自己的需求重新估计，并以该估计的 {lambda} 进入联合求解。"),
    (" Colour-cast curves were admitted by the strength budget (measured ratio {ratio}, budget {budget}).", " 色偏曲线已获强度预算准入（测得比值 {ratio}，预算 {budget}）。"),
    (" Colour-cast curves were admitted: the look error with the curves is \
      {ratio} of the error without them (the strength budget's bound is \
      {bound}), and they re-hued {rehued} of the frame past the rotation \
      budget.",
        " 色偏曲线已采用：加曲线后的观感误差与不加曲线时的比值为 {ratio}（强度预算的上限为 {bound}），并使画面的 {rehued} 超出色相旋转预算。"),
    (" They created {foreign} of the frame in hues the target does not \
      contain.",
        " 它们在目标不含的色相上新增了画面的 {foreign}。"),
    (" The foreign-hue share was not measurable: the target carries too \
      little colour to say which hues are foreign to it.",
        " 目标外色相份额无法测量：目标的色彩太少，无法判定色相是否为它所不含。"),
    (" They changed the widest hue class's hue spread across luminance by \
      {fan} degrees, against a limit of {limit} (a negative value means \
      they narrowed it).",
        " 它们把占比最大的色相类内沿亮度的色相跨度改变了 {fan} 度，上限为 {limit}（负值表示跨度变小）。"),
    (" The hue fan was not measurable: no hue class holds enough of the \
      frame across two luma slices for a fan to have a value.",
        " 色相沿亮度的跨度无法测量：任何色相类都没有在两个亮度切片上占到足够的画面。"),
    (" Colour-cast curves were withheld: they would have fanned one hue \
      class apart across luminance — that class holds {share} of the \
      frame's measurable colour, and the three channel curves would have \
      spread its dark and bright slices {fan} degrees apart (limit \
      {limit}). Every milder version of them the descent could reach \
      either still fanned or bought less than the fit's own quantisation \
      budget, so none shipped. A single-hued region sorted into a hue fan \
      by brightness is not something any develop control can put back.",
        " 色偏曲线已被扣留：它们会把同一个色相类沿亮度拉散——该色相类占画面可测色彩的 {share}，而三条通道曲线会把它的暗部与亮部切片拉开 {fan} 度（上限 {limit}）。下降过程能走到的每一个更温和的版本，要么仍然拉散色相，要么带来的改进不足拟合自身的量化预算，于是一条也没有采用。单一色相的区域被按明暗分选成多个色相，任何显影控件都无法还原。"),
    (" Colour-cast curves were shrunk toward the shape all three channels \
      share: as fitted they would have opened a {fan_before} degree hue \
      fan in a class holding {share} of the frame's measurable colour \
      (limit {limit}), so they were taken back to t = {t} of the fitted \
      cast (1 = as fitted, 0.5 = one curve shared by all three channels, \
      0 = none). The look error with the shrunk curves is {ratio} of the \
      error without them (the strength budget's bound is {bound}), and \
      they re-hued {rehued} of the frame past the rotation budget.",
        " 色偏曲线已向三个通道共有的形状收缩：按拟合原样，它们会在占画面可测色彩 {share} 的色相类内拉开 {fan_before} 度的色相跨度（上限 {limit}），因此把它们收缩到拟合值的 t = {t}（1 = 原样，0.5 = 三个通道共用一条曲线，0 = 不加曲线）。加上收缩后曲线的观感误差与不加曲线时的比值为 {ratio}（强度预算的上限为 {bound}），并使画面的 {rehued} 超出色相旋转预算。"),
    (" The projected curves change that class's hue spread across \
      luminance by {fan_after} degrees, inside the {target} degree target \
      a projection has to reach.",
        " 收缩后的曲线把该色相类沿亮度的色相跨度改变了 {fan_after} 度，在收缩需要达到的 {target} 度目标之内。"),
    (" The projected curves' hue fan was not measurable: no hue class \
      holds enough of the frame across two luma slices for a fan to have \
      a value.",
        " 收缩后曲线的色相沿亮度跨度无法测量：任何色相类都没有在两个亮度切片上占到足够的画面。"),
    (" The finished recipe was read once more against the untouched photo: \
      it sorted one hue class apart across luminance — that class holds \
      {share} of the frame's measurable colour and its dark and bright \
      slices ended {fan} degrees apart, against a limit of {limit} — so \
      the colour-cast curves were taken back out, which brings that class \
      inside the limit.",
        " 成品配方再对照未处理的原片读了一次：它把同一个色相类沿亮度分选开了——该色相类占画面可测色彩的 {share}，其暗部与亮部切片最终相差 {fan} 度，上限为 {limit}——因此把色偏曲线重新取了出来，这使该色相类回到上限之内。"),
    (" The finished recipe was read once more against the untouched photo: \
      it sorted one hue class apart across luminance — that class holds \
      {share} of the frame's measurable colour and its dark and bright \
      slices ended {fan} degrees apart, against a limit of {limit}. Taking \
      the colour-cast curves back out still left {after} degrees, so they \
      were not the cause and they were kept; tone and saturation are what \
      spread that class, and no develop control puts a brightness-sorted \
      hue fan back.",
        " 成品配方再对照未处理的原片读了一次：它把同一个色相类沿亮度分选开了——该色相类占画面可测色彩的 {share}，其暗部与亮部切片最终相差 {fan} 度，上限为 {limit}。把色偏曲线取出来之后仍有 {after} 度，说明起因不是这些曲线，于是把它们保留了下来；把该色相类拉散的是影调与饱和度，而任何显影控件都无法把按明暗分选出来的色相跨度还原。"),
    (" Colour cast handed to the white balance: as fitted on top of \
      {k_before} K / tint {tint_before} the channel curves would have opened \
      a {fan_before} degree hue fan in a class holding {share} of the frame's \
      measurable colour (limit {limit}), so the white balance was searched \
      along the direction those curves pull and moved to {k_after} K / tint \
      {tint_after}, where the curves re-fitted on top of it read {fan_after} \
      degrees on the same census and ship whole. The target's own 12x8 cell \
      means vouched the moved white balance: {converged} of the frame moved \
      closer, {diverged} moved away, and {aligned} moved in the direction its \
      own target asks for.",
        " 色偏已交还白平衡：在 {k_before} K / 色调 {tint_before} 之上按拟合原样，通道曲线会在占画面可测色彩 {share} 的色相类内拉开 {fan_before} 度的色相跨度（上限 {limit}），因此沿这些曲线所拉的方向重新求解白平衡，移到 {k_after} K / 色调 {tint_after}；在其之上重新拟合的曲线在同一普查上读数为 {fan_after} 度，全额发布。移动后的白平衡已按目标自身的 12x8 单元均值担保：画面的 {converged} 更接近目标，{diverged} 反而远离，{aligned} 的移动方向与各自目标要求的方向一致。"),
    (" Colour cast handed to the white balance: as fitted on top of \
      {k_before} K / tint {tint_before} the channel curves would have opened \
      a {fan_before} degree hue fan in a class holding {share} of the frame's \
      measurable colour (limit {limit}), so the white balance was searched \
      along the direction those curves pull. What ships is {k_after} K / tint \
      {tint_after} and no channel curves: the curves re-fitted on top of the \
      moved white balance did not reach the finished recipe. The target's own \
      12x8 cell means vouched the moved white balance: {converged} of the frame \
      moved closer, {diverged} moved away, and {aligned} moved in the direction \
      its own target asks for.",
        " 色偏已交还白平衡：在 {k_before} K / 色调 {tint_before} 之上按拟合原样，通道曲线会在占画面可测色彩 {share} 的色相类内拉开 {fan_before} 度的色相跨度（上限 {limit}），因此沿这些曲线所拉的方向重新求解白平衡。最终发布的是 {k_after} K / 色调 {tint_after}，不带通道曲线：在移动后的白平衡之上重新拟合的曲线没有进入成品配方。移动后的白平衡已按目标自身的 12x8 单元均值担保：画面的 {converged} 更接近目标，{diverged} 反而远离，{aligned} 的移动方向与各自目标要求的方向一致。"),
    (" Global colour cast measured from consistent hue rotation across the populated frame (rotation {rotation} degrees, chroma ratio {ratio}); white balance and saturation were read from population evidence.", " 已从画面中各色相带一致的色相旋转测得全局色偏（旋转 {rotation} 度，色度比 {ratio}）；白平衡和饱和度取自整体证据。"),
    (" High-strength fit disclosed unsupported movement in {kind}: {ranges}. The controls were retained, but confidence is capped by the strength budget.", " 高强度拟合显示 {kind} 中没有双侧证据的移动：{ranges}。控制保留，置信度受强度预算限制。"),
    // Enumerated ARGUMENT values (`rationale::values`), substituted through
    // `tr_value`; the fit also carries native-mask and band outcomes here.
    ("luma ranges", "明度范围"),
    ("hue bands", "色相带"),
    ("evidence cells", "证据格"),
    ("tone controls", "影调控件"),
    ("white balance", "白平衡"),
    ("chroma dials", "色度控件"),
    ("channel curves", "通道曲线"),
    ("bitmap", "位图"),
    ("four gradients", "4 条渐变"),
    ("unmeasured", "未测量"),
    ("unmeasured (hard mask)", "未测量（原始蒙版）"),
    ("native trial gated", "原生蒙版试算未通过"),
    ("band estimator", "分带拟合"),
    ("boundary budget", "边界预算"),
    ("deltaE margin", "色差余量"),
    ("zone do-no-harm", "区域不退步"),
    ("frame do-no-harm", "整幅不退步"),
    ("boundary regression", "边界退步"),
    ("ramp steeper than target", "过渡比目标陡"),
    (" {n} AI mask(s) the proposal asked for were cut by the local segmenter (an approximation of the named part, not a hand-drawn selection).",
        " 方案要求的 {n} 个 AI 蒙版已由本地分割器切出（是对所指部分的近似，不是手画的选区）。"),
    (" AI mask \"{name}\" asked for by the proposal was carried but NOT rendered ({why}).",
        " 方案要求的 AI 蒙版「{name}」已保留但未渲染（{why}）。"),
    (" {n} face or eye mask(s) the proposal asked for were outlined on this computer by the face finder (MediaPipe).",
        " 方案要求的 {n} 个脸部或眼睛蒙版已由本机的人脸查找（MediaPipe）勾出。"),
    (" Face mask \"{name}\" asked for by the proposal was left out ({why}).",
        " 方案要求的脸部蒙版「{name}」未加入（{why}）。"),
    (" [the proposal exceeded recipe limits — discarded {dropped}]",
        " [该提案超出了配方上限——已丢弃 {dropped}]"),
    // ── Settings ────────────────────────────────────────────────────────────
    ("Language", "语言"),
    ("Match a look (reverse-fit)", "反推配方"),
    ("Analysis model — every AI call except image generation: AI Analyze, AI adjust, the AI review, spot detection", "分析模型 —— 图像生成以外的全部 AI 调用：AI 分析、AI 调整、AI 打分、瑕疵检测"),
    ("Provider", "提供方"),
    ("Model", "模型"),
    ("Base URL", "基础 URL"),
    ("API Key", "API 密钥"),
    ("key set — blank keeps it", "已设密钥 — 留空则保留"),
    ("no key set", "未设密钥"),
    ("Image model — generates or edits images", "图像模型 —— 生成或修改图像"),
    ("Sign in with ChatGPT (via the local Codex bridge)", "用 ChatGPT 订阅（经本机 Codex 桥）"),
    ("OAuth (Claude CLI)", "OAuth（Claude CLI）"),
    ("API (OpenAI-compatible)", "API（兼容 OpenAI）"),
    ("fetching…", "拉取中…"),
    ("🔄 Fetch models", "🔄 拉取可用模型"),
    ("List the models this endpoint serves (GET /models) so you can pick instead of guess — and a live reachability check for the bridge/API. Uses the key/token typed above; a saved key is only used at the endpoint it was saved for.",
        "列出该端点提供的模型（GET /models），可挑选而非猜测 —— 并对桥接/API 做一次连通性检查。使用上方输入的密钥/令牌；已保存的密钥只会用于保存它时的那个端点。"),
    ("{chat} chat · {image} image", "{chat} 对话 · {image} 图像"),
    ("Bridge URL", "桥接地址"),
    ("Image-gen model", "生图模型"),
    ("Bridge password", "桥接口令"),
    ("set — blank keeps it", "已设 — 留空则保留"),
    ("the password set in the bridge's own config (api-keys) — it stays on this computer and is not an OpenAI key", "桥接程序配置里设置的口令（api-keys），只在本机使用，不是 OpenAI 密钥"),
    ("Uses your ChatGPT subscription through the Codex bridge (CLIProxyAPI) running on this computer — no OpenAI key. To set it up: download CLIProxyAPI from its GitHub releases, start it, sign in with your ChatGPT account when it asks, and paste the api-keys value from its configuration file as the bridge password below. Start the bridge before an edit, or the call cannot connect. Generated images are capped at about 1.5 MP by the subscription; for full-resolution edits switch to API with a real key.",
        "通过本机运行的 Codex 桥（CLIProxyAPI）使用你的 ChatGPT 订阅 —— 无需 OpenAI 密钥。安装：从 CLIProxyAPI 的 GitHub 发布页下载并启动，按提示完成 ChatGPT 验证，再把它配置文件里的 api-keys 值填到下面的桥接口令。编辑前先启动桥，否则无法连接。生成图受订阅限制，约 1.5 MP 封顶；要全分辨率编辑请切换到 API 并用真实密钥。"),
    ("This endpoint's model list names no model for this call. Type the model id your provider documents for it, or add a \"models\" entry to the template that lists them.",
        "这个接口的模型清单里没有可用于这个调用的模型。请填服务商文档里写的模型名，或在模板里加一项 \"models\"，指向列出这些模型的地址。"),
    ("Tip: gpt-image-1.5 keeps the photo most faithful (input_fidelity); newer models like gpt-image-2 ignore that lock and edit more freely.",
        "提示：gpt-image-1.5 对照片最忠实（input_fidelity）；gpt-image-2 等较新模型会忽略该锁定、编辑更自由。"),
    ("Save settings", "保存设置"),
    ("saved → {path}", "已保存 → {path}"),
    ("saved → {path} — but this file sits in the shared temp folder, which is not trusted with keys: the API key and base URL fields will be ignored (only the models are read). Set AUTOSHADE_DATA_DIR to a folder only you can write and save again.",
        "已保存 → {path} — 但这个文件位于所有用户共用的文件夹，不受信任保存密钥：API 密钥和 base URL 字段将被忽略（只读取模型名）。请把 AUTOSHADE_DATA_DIR 设为只有你能写入的文件夹后再保存。"),
    ("save failed: {err}", "保存失败: {err}"),

    // ── Local adjustments (masks) ────────────────────────────────────────────
    ("Linear", "线性"),
    ("Shaped gradient", "实测渐变"),
    ("Radial", "径向"),
    ("Bitmap", "位图"),
    // The mask-row kind label for a Lightroom `Mask/Aggregate` group.
    ("Brush", "画笔"),
    ("mask", "蒙版"),
    ("Sky (reverse-fit)", "天空（反推）"),
    ("Land (reverse-fit)", "地景（反推）"),
    // The Portraits mode's mask rows (`MaskRole::en_name`, v1.14.0).
    ("Face", "脸部"),
    ("Eyes", "眼睛"),
    ("Skin", "皮肤"),
    ("Background", "背景"),
    // The Portraits panel (`panels/portrait.rs`, v1.14.0).
    ("Finding the people and faces… (the first run downloads the models)",
        "正在找人物和脸…（第一次运行会下载模型）"),
    ("Could not find the people: {err}",
        "没能找到人物：{err}"),
    ("Part of the search did not work: {err}",
        "有一部分没找成：{err}"),
    ("Making the portrait look…",
        "正在做人像效果…"),
    ("Find the people first: the skin, eyes and background tools work on what is found.",
        "先找到人物：皮肤、眼睛和背景的工具都作用在找到的部分上。"),
    ("Finding the people and faces…",
        "正在找人物和脸…"),
    ("No face found in this photo",
        "这张照片里没找到脸"),
    ("Found 1 face",
        "找到 1 张脸"),
    ("Found {n} faces",
        "找到 {n} 张脸"),
    ("The people were found on the base layer: switch to it to adjust them, or find them again here.",
        "人物是在底层里找到的：切换到底层去调整，或在这里重新查找。"),
    ("The people were found on the manual layer: switch to it to adjust them, or find them again here.",
        "人物是在手动层里找到的：切换到手动层去调整，或在这里重新查找。"),
    ("Find the people and faces first (the first group).",
        "请先找到人物与脸（第一组）。"),
    ("People and background",
        "人物与背景"),
    ("🤖 Find people and faces",
        "🤖 找到人物与脸"),
    ("Finds the person and every face on this computer (MediaPipe finds the faces and eyes — install it with pip install mediapipe). The first run downloads the models.",
        "在这台电脑上找出人物和每一张脸（脸和眼睛由 MediaPipe 找，需要先 pip install mediapipe）。第一次运行会下载模型。"),
    ("✨ AI portrait look",
        "✨ AI 人像一键"),
    ("The AI looks at this photo and gives it a portrait look: softer skin, brighter eyes, a calmer background — Ctrl+Z goes back. Needs a service key in Settings (⚙).",
        "AI 看这张照片，给它人像效果：皮肤更柔、眼睛更亮、背景更安静——Ctrl+Z 可退回。需要在设置（⚙）里填服务密钥。"),
    ("Soften skin",
        "柔肤"),
    ("Smooths the skin's fine texture; the face's shape and the eyes stay as they are.",
        "淡化皮肤的细纹理；脸的轮廓和眼睛保持原样。"),
    ("Skin warmth",
        "肤色冷暖"),
    ("Cooler to the left, warmer to the right — on the skin only.",
        "向左更冷，向右更暖——只作用在皮肤上。"),
    ("Skin colour intensity",
        "肤色鲜艳度"),
    ("Paler to the left, richer to the right — on the skin only.",
        "向左更淡，向右更鲜艳——只作用在皮肤上。"),
    ("Keep skin natural",
        "保护皮肤不过度"),
    ("🤖 Remove blemishes",
        "🤖 去掉斑点"),
    ("The AI finds small spots and blemishes on the face, and each is healed from the skin around it; only spots on the face are healed, and the heal of a spot at the face's edge reaches a little past it — Ctrl+Z goes back. Needs a service key in Settings (⚙).",
        "AI 找出脸上的小斑点和小瑕疵，用周围的皮肤一一修掉；只修脸上的斑点，脸边上的斑点修的时候会稍微越过脸的边缘——Ctrl+Z 可退回。需要在设置（⚙）里填服务密钥。"),
    ("Removing blemishes on the face… (~10-30s)",
        "正在去掉脸上的斑点…（约 10-30 秒）"),
    ("healed {n} spot(s) on the face → {path} (spots elsewhere were left alone — Ctrl+Z goes back)",
        "脸上已修掉 {n} 处 → {path}（别处的斑点没修——Ctrl+Z 可退回）"),
    ("No spots on the face to heal — nothing was changed ({n} found elsewhere were left alone)",
        "脸上没有要修的斑点——照片没有改动（别处找到的 {n} 处保持原样）"),
    ("On: skin colour can be made only a little richer, warmer, cooler or shifted in tone, softening stops before the skin looks fake, and skin is never sharpened. This holds for your own changes and for the AI's.",
        "开着时：肤色只能稍微变鲜艳、变暖、变冷或偏色，柔肤会在皮肤显得假之前停下，皮肤也不会被锐化。你自己的调整和 AI 的调整都一样。"),
    ("Skin kept natural: 1 value brought back within the limits",
        "已保护皮肤不过度：1 个数值已拉回限度内"),
    ("Skin kept natural: {n} values brought back within the limits",
        "已保护皮肤不过度：{n} 个数值已拉回限度内"),
    ("Brighten eyes",
        "眼睛提亮"),
    ("Lifts the eyes a little.",
        "把眼睛稍微提亮。"),
    ("Crisp eyes",
        "眼睛清晰"),
    ("Brings out the detail in the eyes.",
        "让眼睛的细节更清晰。"),
    ("🤖 Prepare the background blur",
        "🤖 准备背景虚化"),
    ("Measures how far away every part of the photo is, on this computer (the first run downloads a 1.3 GB model); then the blur sliders appear.",
        "在这台电脑上测出照片里每个部分有多远（第一次运行会下载约 1.3 GB 的模型）；之后会出现虚化滑杆。"),
    ("Sharp range",
        "清晰范围"),
    ("How deep the sharp part of the picture is, around the face.",
        "以脸为中心，画面里清晰部分的前后深度。"),
    ("Keep the person sharp",
        "人物保持清晰"),
    ("The whole person stays sharp, however far the blur reaches.",
        "不管虚化多强，整个人都保持清晰。"),
    ("Darken background",
        "背景压暗"),
    ("Everything but the person, a little darker.",
        "除人物以外的部分稍微变暗。"),
    ("Fade background colour",
        "背景淡化颜色"),
    ("Everything but the person, a little greyer.",
        "除人物以外的部分颜色稍微变淡。"),

    // ── Gallery / Library ─────────────────────────────────────────────────────
    ("Library", "图库"),
    ("{dir} · {count} photos", "{dir} · {count} 张照片"),
    ("Copy recipe", "复制配方"),
    ("Copy every develop setting from the current photo", "复制当前照片的全部 develop 参数"),
    ("Recipe copied — Ctrl/⌘+click to pick several, then “Paste”", "配方已复制 — Ctrl/⌘+点击选多张，再「粘贴」"),
    ("Paste", "粘贴"),
    ("Paste ({n})", "粘贴 ({n})"),
    ("Writes each photo's develop into your develop store. Leaves library files untouched, renders nothing.",
        "把每张照片的显影写入显影库。不动库文件、不渲染成品。"),
    ("Render", "渲染"),
    ("Render ({n})", "渲染 ({n})"),
    ("Each renders by its own saved develop from the store (neutral develop if none) → <Destination>/<name>.developed.*, using the current format / long-edge / sharpening / quality; AI Denoise sits out the batch.",
        "每张按它在显影库里保存的显影出图（没有则中性显影）→ <目标位置>/<名>.developed.*，用当前格式/长边/锐化/质量；AI Denoise 不参与批量"),
    ("Deselect", "取消选择"),
    ("Unpick every photo — Ctrl/⌘+click picks or unpicks one", "取消全部多选 — Ctrl/⌘+点击可逐张选中或取消"),
    // What a greyed batch verb is waiting for (its hover text while greyed).
    ("Open a photo first — click a thumbnail below.", "先打开一张照片 — 点下面的缩略图。"),
    ("Copy a recipe, then Ctrl/⌘+click the photos to paste it onto.", "先复制配方，再 Ctrl/⌘+点击要粘贴到的照片。"),
    ("Ctrl/⌘+click photos to pick them first.", "先 Ctrl/⌘+点击选中照片。"),
    ("Paste crop / straighten too", "粘贴时含裁剪/拉直"),
    ("Off by default — composition rarely transfers between photos", "默认不带几何 — 构图在照片间通常不可复用"),
    ("Open a folder to browse your photos here.", "打开一个文件夹，在此浏览照片。"),
    // Round-12 阶段5 empty-state ladder: empty folder ≠ no folder, and the
    // controls panel / first develop say what happens next instead of
    // dead-ending in a bare label.
    ("No photos in this folder — RAW / JPEG / PNG / TIFF would show up here.",
        "此文件夹里没有可显示的照片——RAW / JPEG / PNG / TIFF 都会出现在这里。"),
    ("Click a thumbnail in the Library, or press Ctrl+O.",
        "点击图库缩略图，或按 Ctrl+O 打开照片。"),
    ("Preparing preview…", "正在准备预览…"),
    ("No masks yet — draw one with the tools above; AI Analyze adds its own too.",
        "还没有蒙版——用上面的工具画一个；AI 分析也会自动添加。"),
    ("✓ selected", "✓ 选中"),
    ("● edited", "● 已编辑"),

    // ── Retouch (reimagine / fill / heal / clone) ─────────────────────────────
    ("Retouch", "修饰"),
    ("Generate whole image", "AI 生成出片"),
    ("✨ Generate image", "✨ AI 生成出片"),
    ("Adjust generated image",
        "调整 AI 生成图"),
    ("✨ Adjust",
        "✨ 调整"),
    ("what to change — e.g. make the sky bluer, remove the wires on the left; blank with a painted area = remove",
        "要改什么——例如：把天空调蓝、去掉左边的电线；涂抹了区域且留空＝移除"),
    ("painted area only",
        "只改涂抹区域"),
    ("whole image (paint an area to limit it)",
        "整张图（涂抹可限定范围）"),
    ("select a ✨ AI generated card (or its ✎ edit) first",
        "先选中一个「✨ AI 生成」变体（或它的「✎」编辑变体）"),
    ("Change the generated picture with the prompt: the whole image, or only the painted area when this section's brush has strokes (blank = remove there). One gpt-image call per adjust — costs per image. The result is a new ✨ AI generated card; this card stays as it is; crop / straighten are not carried (set them on the new card). Needs an image API (OPENAI_API_KEY, or the OAuth image bridge in Settings).",
        "用提示词修改生成图：本节的画笔没有涂抹时调整整张图，有涂抹时只重新生成涂抹区域（留空＝移除该区域的内容）。每次调整调用一次 gpt-image，按张付费。结果是一个新的「✨ AI 生成」变体；当前变体保持原样；裁剪／拉直不带过去（请在新变体上设置）。需图像 API（OPENAI_API_KEY，或设置里的 OAuth 图像桥）。"),
    ("adjusting generated image via gpt-image… (high quality can run minutes — progress in the status bar; ✕ Cancel to stop)",
        "正在通过 gpt-image 调整生成图…（高质量可能需要几分钟——进度见状态栏；点 ✕ 取消可停止）"),
    ("adjusted → new ✨ card (painted area only)",
        "已调整 → 新的 ✨ 变体（只改涂抹区域）"),
    ("adjusted → new ✨ card (whole image, divergence D = {d})",
        "已调整 → 新的 ✨ 变体（整张图，结构偏离 D = {d}）"),
    ("adjusted → new ✨ card (whole image)",
        "已调整 → 新的 ✨ 变体（整张图）"),
    ("Repaint the whole image with gpt-image, styled by the prompt on the left (empty = a neutral finished develop). Repainted pixels = not faithful; the result is added as an 「AI generated」 variant at the bottom and switched to; it stays as generated, and your tweaks continue on an ✎ card beside it. Models that accept any size (gpt-image-2) reach ~8MP, others ~1.5K. Needs an image API (OPENAI_API_KEY, or the OAuth image bridge in Settings).",
        "用 gpt-image 直接重绘整张图（风格取左侧提示词；留空=中性成片方向）。重绘像素=非保真；生成后自动加入底部「AI 生成」变体并切过去；它保持原样，你的微调会转到旁边的「✎」变体上继续。支持任意尺寸的模型（gpt-image-2）可达 ~8MP，其余 ~1.5K。需图像 API（OPENAI_API_KEY，或设置里的 OAuth 图像桥）。"),
    ("style to repaint toward — e.g. golden-hour glow, moody film look",
        "想重绘成的风格——如「金色黄昏氛围」「胶片低饱和」"),
    // R23-6 B, 2026-12-20: the reverse-fit target is a reference file or
    // any card, so the empty-state line names both entries.
    ("Pick a reference below, or choose a card under To:, to reverse-fit a recipe.",
        "在下面选一张参考图，或者在「目标」里选一个变体，才能反推配方。"),
    ("The target and the starting point are the same card — pick another card under To:, or choose a reference.",
        "目标和起点是同一个变体——在「目标」里换一个变体，或者选一张参考图。"),
    ("Choose reference…", "选择参考图…"),
    // 2026-09-30: the reverse-fit names its source and its target.
    ("From:", "起点："),
    ("Automatic · {card}", "自动 · {card}"),
    ("To: {card}", "目标：{card}"),
    ("To:", "目标："),
    ("The card whose look the reverse-fit solves for: any card in the strip, as it would export. Automatic = the card you are on.",
        "反推要还原的是哪个变体的样子：变体条里哪个都行，按它导出时的样子算。自动 = 你当前所在的变体。"),
    ("The negative the reverse-fit starts FROM: the ▣ original, or a ◈ denoised / ▦ stacked master. Automatic = the ◈ / ▦ card you stand on, else the first one in the strip, else ▣.",
        "反推的起点底片：▣ 原片，或 ◈ 去噪 / ▦ 堆栈底片。自动 = 你所在的 ◈ / ▦ 变体，否则变体条里的第一个，都没有则用 ▣。"),
    ("Reverse-fit toward ANY finished version of THIS SAME photo — your own \
      Lightroom/Capture One export, the camera's JPEG, a TIFF, or another RAW \
      (developed neutrally first). The fit solves the develop parameters that \
      reproduce that file's look and leaves your pixels untouched. It must be \
      the same frame: a different picture is warned about, not refused, and \
      its result means nothing.",
        "把本图的任意一张成品当作反推目标——你自己在 Lightroom / Capture One 导出的成片、相机直出 JPEG、TIFF，或另一个 RAW（会先中性显影）。反推求解的是能重现该文件观感的显影参数，不动你的像素。它只能是同一张照片：换成别的画面只会得到警告而不会被拒绝，而那样的结果没有意义。"),
    ("Forget this reference and go back to the card chosen under To:",
        "清除这张参考图，改回「目标」里选的变体"),
    ("Reverse-fit recipe", "反推配方"),
    ("Render device", "渲染设备"),
    ("CPU", "CPU"),
    ("GPU", "GPU"),
    ("Use the GPU for supported reverse-fit previews. Fall back to CPU automatically.",
        "使用 GPU 加速反推预览。显卡不可用或不支持当前调整时，自动回退到 CPU。"),
    // The explainer is shared with the fit prompt (v1.17.0), so the fold's
    // own tail — the dial ABOVE the button — is a pair of its own.
    ("Statistical fit: reverse the freshly generated look into editable develop params (local, no API cost). The result is the base layer of a new card, and your own sliders over it start at 0; hit Export to render the full-resolution result.",
        "统计拟合：把刚生成的观感反解成可编辑的 develop 参数（本地运算，无 API 费）。结果是一张新变体的底层，你自己的滑杆在上面从 0 开始；再点「导出」可出全分辨率成品。"),
    ("Extract style", "提取风格提示词"),
    ("Compare the original / generated images and have the vision model write a reusable style prompt: auto-fills the Generate image prompt (ready to restyle other photos) and saves <stem>.style.txt in the delivery folder.",
        "对比 原图/生成图，让 vision 模型写一段可复用的风格 prompt：自动填入「AI 生成出片」提示词（可直接给别的照片重绘用）并把 <stem>.style.txt 存到成片文件夹。"),
    ("After generating, use 「Reverse-fit recipe」 to turn the look into an editable base layer (the full-resolution way).",
        "生成后可「反推配方」把观感变成可编辑的底层（全分辨率的正道）。"),
    // 2026-09-27: every brush tool's fold carries its own arm / clear pair
    // and its own painted area (`BrushOwner`); the one shared 「Paint mask」
    // checkbox and 「Clear brush」 are retired.
    ("🖌 Paint area", "🖌 涂抹区域"),
    ("Brush over the area this tool works on (box-select pauses while the brush is armed); click again or press Esc to put the brush away. Each tool keeps its own painted area.",
        "在这个工具要处理的区域上涂抹（画笔打开时框选暂停）；再点一次或按 Esc 收起画笔。每个工具各有自己的涂抹区域。"),
    ("Wipe this tool's painted area (the other tools' areas stay)",
        "清空这个工具的涂抹区域（其他工具的不动）"),
    ("Generative Fill", "生成填充"),
    ("what to change — e.g. remove the wires on the left, make the sky bluer; or paint an area (empty then removes it)",
        "要改什么——例如：去掉左侧的电线、让天空更蓝；或涂抹区域（留空即移除涂抹的内容）"),
    // R22 #16: one 「Full-res」 key served FOUR checkboxes in three panels (fill
    // here, heal + clone below, denoise in Develop · Detail) with three different
    // gates — RAW-only for fill, both source types for the rest. Each label now
    // names its verb, so a single retired key becomes four.
    ("Full-res fill", "全分辨率填充"),
    ("Composite onto the full-sensor develop (slow, RAW only)", "合成到全分辨率显影上（慢，仅 RAW）"),
    // L09#4: heal honours --full-res on baked sources too (since b4c6c30);
    // "RAW only" was fill's semantics, copied and never re-synced. The new
    // text names the omission consequence the old one hid.
    ("Full-res heal", "全分辨率修复"),
    ("Heal at full resolution (slow; without it the retouched image is saved at 2048px)",
        "在全分辨率上修复（慢；不勾选时修饰结果按 2048px 保存）"),
    ("gpt-image render quality — higher looks better and costs more per image",
        "gpt-image 出图质量 — 越高画质越好、单张费用也越高"),
    ("high", "高"),
    ("medium", "中"),
    ("low", "低"),
    ("Remove / Fill", "移除 / 填充"),
    ("✨ AI edit", "✨ AI 修改"),
    ("Send this card's picture, without its manual layer and its lens blur, with your words and no painted area: the model decides where to change it, and only what it changed lands as a fill layer over the base layer (gpt-image API call — costs per image)",
        "把这个变体的画面（不含手动层和镜头虚化）和你的文字发给模型，不涂抹：由模型决定改动的位置，只有它改动的部分作为填充图层盖在底层之上（gpt-image API 调用，按图计费）"),
    ("Write what to change and press ✨ AI edit — the model finds where. Or paint an area first: an empty prompt then removes it, words fill it. Either way the result is a fill layer over this card (its own pixels never change), levelled to the colours around it. Later slider changes on the manual layer reach it too; after a large change to the base layer, run it again. Needs an image API (OPENAI_API_KEY, or the OAuth image bridge in Settings).",
        "写下要改什么，点「✨ AI 修改」——由模型找位置；或先涂抹区域：提示词留空即移除，写字则填入。结果都作为填充图层盖在这个变体之上（它的像素不变），并按周围的颜色对齐。之后在手动层上的调整对它同样有效；底层改动较大后请重新生成。需图像 API（OPENAI_API_KEY，或设置里的 OAuth 图像桥）。"),
    ("Fill layers on this card", "这个变体的填充图层"),
    ("{n} fill layer(s) not pasted — they are the source photo's own pixels", "{n} 个填充图层未粘贴——它们是源照片自己的像素"),
    ("Fill layer {n}", "填充图层 {n}"),
    ("Show or hide this fill layer — a hidden one is kept and saved with the card", "显示或隐藏此填充图层——隐藏的仍保留并随这个变体保存"),
    ("Remove this fill layer from the card (Ctrl+Z brings it back)", "从这个变体移除此填充图层（Ctrl+Z 可恢复）"),
    ("Fill opacity", "填充不透明度"),
    ("How strongly this fill layer covers the develop under it; 100% is the fill as it was made.", "此填充图层盖住下方调色的程度；100% 即生成时的原样。"),
    ("Heal (pixel)", "去瑕疵（像素）"),
    // v1.5.0 F9 — Lightroom's own spot removal, imported and re-solved.
    ("Imported removal", "导入的移除"),
    (
        "Lightroom removed {n} area(s) here; re-solved from this photo's own pixels.",
        "Lightroom 在这里移除了 {n} 处，已从这张照片自己的像素重解。",
    ),
    (
        "{n} of them were synthesised by Adobe — those pixels are not in the sidecar, so what you see is this app's repair.",
        "其中 {n} 处是 Adobe 合成的，像素不在侧车里，画面上是本程序的修补。",
    ),
    ("✨ Regenerate those areas", "✨ 重新生成这些区域"),
    (
        "Paint the synthesised areas into Generative Fill's painted area and run the generative model over exactly them — an empty prompt removes, and the result lands as a fill layer over this card (gpt-image API call — costs per image)",
        "把这些合成区域画进「生成填充」的涂抹区域，只对它们跑生成式模型，空提示词即移除，结果作为填充图层盖在这个变体之上（按图计费）",
    ),
    ("🤖 AI heal (auto)", "🤖 AI 去瑕疵 (auto)"),
    ("Heal area", "修复涂抹区域"),
    ("AI auto-detects dust / blemishes, or paint a mask and Heal it. Pixel retouch from surrounding pixels; saved to the delivery folder.",
        "AI 自动识别灰尘/瑕疵，或涂抹蒙版后修复。按周围像素做像素级修饰；存到成片文件夹。"),
    ("Clone Stamp", "仿制图章"),
    // ✓ (geometric) since 阶段5 — one finish-glyph family with 「✓ Apply」.
    ("✓ Done", "✓ 完成"),
    ("Stamp: Alt+click to set the source → brush the target area → 「⎘ Clone painted area」",
        "图章：Alt+点击取源点 → 画笔涂目标区 → 「⎘ 克隆已涂区域」"),
    ("⎘ Clone area", "⎘ 克隆已涂区域"),
    ("Full-res clone", "全分辨率克隆图章"),
    ("Clone at full resolution (slow; without it the retouched image is saved at 2048px)",
        "全分辨率克隆（慢；不开启时修饰结果按 2048px 保存）"),
    ("Photoshop-style clone stamp: Alt+click to sample a source (cross marker), brush the area to cover, and pixels are carried over as-is from the source (feathered edges, no tone matching). Local compute, saves a pixel master in the delivery folder.",
        "Photoshop 的仿制图章：Alt+点击取源（十字标记），画笔涂要覆盖的区域，按源点原样搬运像素（羽化边缘、不做色调匹配）。本地运算，像素母版存到成片文件夹。"),

    // ── Develop · shared slider helper ───────────────────────────────────────
    // NOT 归零: five sliders reset to a non-zero default (Temp 5500, Blending/
    // Midpoint 50, Lum. high 1.0, Feather 0.1) — matches 重置为默认值 in F1.
    ("double-click / right-click resets · hover + ↑/↓ nudges (Shift ×10)",
        "双击 / 右键恢复默认值 · 悬停按 ↑/↓ 微调（Shift ×10）"),

    // ── Develop · panel + Tone & WB ──────────────────────────────────────────
    ("Develop", "显影"),
    ("Tone & WB", "色调"),
    ("Custom white balance (off = as-shot)", "自定义白平衡（关=按拍摄值）"),
    ("as shot ≈ {k} K · tint {t}", "拍摄时 ≈ {k} K · 色调 {t}"),
    ("{n} XMP numeric setting(s) unreadable ({list}) — read as neutral",
     "XMP 有 {n} 个数值设置读不了（{list}）——按中性值读入"),
    // The .xmp question (actions.rs, xmp_prompt_layer / read_xmp_in).
    ("An .xmp file sits beside this photo", "这张照片旁边有一个 .xmp 文件"),
    ("This photo carries adjustments from another program", "这张照片里带着别的软件存的调整"),
    ("It holds adjustments saved by another program (Lightroom, for example). Read them in?",
     "里面是别的软件（比如 Lightroom）存下的调整。要读进来吗？"),
    ("They were written into the file itself. Read them in?", "这些调整写在照片文件里面。要读进来吗？"),
    ("Reading them in is one step you can undo. Nothing is saved until you press Ctrl+S.",
     "读进来算一步操作，可以撤销；按 Ctrl+S 之前什么都不会保存。"),
    ("You will not be asked again unless the file changes.", "这个文件不变，就不会再问。"),
    ("Don't read", "不读"),
    ("Read them in", "读进来"),
    ("Adjustments read in from {file} — not saved yet (Ctrl+S saves, Ctrl+Z undoes)",
     "已读进 {file} 里的调整——还没保存（Ctrl+S 保存，Ctrl+Z 撤销）"),
    ("{file} was not read", "没有读 {file}"),
    ("your answer could not be recorded ({err}) — you may be asked about this file again",
     "这次的选择没能记下（{err}）——之后可能还会再问"),
    ("Switched to the ▣ Original variant first — an .xmp describes the photo itself, not an AI-generated image",
     "已先切到「▣ 原片」变体——.xmp 里的调整是给照片本身用的，不是给 AI 生成图用的"),
    ("This photo has no variant on its own pixels to read the .xmp into",
     "这张照片没有用它自己画面的变体，.xmp 读不进来"),
    ("{file} holds no adjustments AutoShade can read", "{file} 里没有 AutoShade 能读的调整"),
    ("This photo has adjustments saved in AutoShade", "这张照片在 AutoShade 里存过调整"),
    ("{n} unreadable item(s) skipped during the folder scan",
     "扫描文件夹时跳过了 {n} 个不可读条目"),
    ("bitmap raster unreadable ({list}) — this mask currently has NO effect",
     "位图蒙版栅格无法读取（{list}）——该蒙版当前无效"),
    ("💧 Click in image…", "💧 点击图中…"),
    ("💧 Eyedropper", "💧 吸管"),
    ("Click a spot in the image that should be neutral grey/white to auto-solve Temp/Tint (same forward model as the engine). Click again to cancel.",
        "点击图中应为中性灰/白的位置，自动解算色温/色调（与引擎同一正向模型）。再次点击取消。"),
    ("WB eyedropper: click a spot that should be neutral grey/white", "白平衡吸管：点击应为中性灰/白的区域"),
    ("Temp (K)", "色温 (K)"),
    ("Tint", "色调"),
    ("Exposure", "曝光"),
    ("Contrast", "对比度"),
    ("Highlights", "高光"),
    ("Shadows", "阴影"),
    ("Whites", "白色"),
    ("Blacks", "黑色"),

    // ── Develop · Presence / Detail ──────────────────────────────────────────
    ("Curves", "曲线"),
    // v1.5.0 — the parametric tone curve inside Curves. Its outer regions
    // reuse the Tone section's 「Highlights / Shadows」 pairs: same word,
    // same tonal idea.
    ("Parametric curve", "参数曲线"),
    ("Lights", "亮调"),
    ("Darks", "暗调"),
    ("Shadow split", "阴影分界"),
    ("Midtone split", "中间调分界"),
    ("Highlight split", "高光分界"),
    ("Presence", "质感"),
    ("Clarity", "清晰度"),
    ("Dehaze", "去朦胧"),
    ("Vibrance", "自然饱和度"),
    ("Saturation", "饱和度"),
    ("Detail", "细节"),
    ("Sharpening", "锐化"),
    ("Noise Reduction", "降噪"),
    // R25 B3 — the eight detail axes (carried then, rendered since v1.5.0). Qualified labels for the
    // same reason the Effects block below states: the bare 「Detail」 is
    // already the section title, and 「Amount」 is already mask strength.
    ("Sharpen radius", "锐化半径"),
    ("Sharpen detail", "锐化细节"),
    // 「边缘保护」 would be the natural gloss, but 护 (U+62A4) is outside the
    // embedded font subset — and the Chinese UI must not depend on the
    // machine having a CJK font.
    ("Sharpen masking", "边缘蒙版"),
    ("Noise detail", "降噪细节"),
    ("Noise contrast", "降噪对比"),
    ("Colour noise reduction", "彩色降噪"),
    ("Colour noise detail", "彩噪细节"),
    ("Colour noise smoothness", "彩噪平滑度"),
    ("Colour noise: the linear stage has one strength; detail and smoothness apply to sources without a mosaic", "彩色降噪：线性阶段只有一个强度；细节与平滑度只作用于没有传感器马赛克的来源"),
    // R23-1b: the two new PER-MASK sliders. Distinct labels from the global
    // 「锐化」/「色相」 on purpose — these are the local, signed/rotating forms,
    // and the tooltips carry the difference.
    ("Sharpness", "局部锐化"),
    ("Sharpens inside the mask when positive and SOFTENS when negative (the global 「Sharpening」 has no negative half). Same radius as the global one.",
        "正值在蒙版内锐化，负值柔化（全局「锐化」没有负值一半）。半径与全局一致。"),
    ("Hue shift", "色相旋转"),
    ("Rotates every colour inside the mask (±100 = ±30°) — unlike the global color mixer, which moves one color band across the whole frame.",
        "旋转蒙版内的所有颜色（±100 = ±30°）——不同于全局颜色混合器：那个是把某一色段在整幅画面上移动。"),
    // The mask Color swatch (crs:LocalToningHue / LocalToningSaturation) —
    // Lightroom's mask panel calls it 「颜色」; 「颜色染色」 keeps it apart from
    // the 「颜色」 group caption it sits under.
    ("Color tint", "颜色染色"),
    ("Lightroom's mask Color swatch: shifts every colour inside the mask, neutral and coloured alike, toward 「Color tint hue」 — most in the midtones, never brighter or darker. Unlike 「Hue shift」, which turns colours by an angle.",
        "Lightroom 蒙版的「颜色」色板：把蒙版内的每种颜色（中性色和有色一样）推向「颜色染色色相」——中间调推得最多，不会变亮也不会变暗。不同于「色相旋转」：那个是把颜色转一个角度。"),
    ("Color tint hue", "颜色染色色相"),
    ("The hue (0–360°) 「Color tint」 pushes toward, on Lightroom's own wheel. Does nothing until 「Color tint」 is above 0.",
        "「颜色染色」推向的色相（0–360°），用 Lightroom 自己的色环。「颜色染色」大于 0 之前不起作用。"),

    // ── Develop · Color Mixer (HSL) + Grading ────────────────────────────────
    ("Color Mixer (HSL)", "颜色混合器"),
    ("Reset all", "全部重置"),
    ("Hue", "色相"),
    ("Luminance", "明度"),
    ("Color Grading", "颜色分级"),
    ("Blending", "混合"),
    ("Balance", "平衡"),
    // HSL_BANDS labels (Color Mixer band picker).
    ("Red", "红"),
    ("Orange", "橙"),
    ("Yellow", "黄"),
    ("Green", "绿"),
    ("Aqua", "青"),
    ("Blue", "蓝"),
    ("Purple", "紫"),
    ("Magenta", "洋红"),
    // v1.5.0 — the rest of Lightroom's Color Mixer: the B&W treatment, whose
    // eight-band grey mix stands where the colour tabs do while it is on, and
    // the Point Color swatches with the eyedropper that makes them.
    ("Black & White", "黑白"),
    ("B&W mix", "黑白混合"),
    ("Point Color", "点颜色"),
    ("💧 Pick a color", "💧 取色"),
    ("Click a colour in the image to add a swatch; its sliders then move that colour alone. Click again to cancel.",
        "单击图中的颜色添加色样；之后它的滑块只移动这一种颜色。再次单击取消。"),
    ("Point Color eyedropper: click the colour to adjust", "点颜色吸管：点击要调整的颜色"),
    ("Swatch {n}", "色样 {n}"),
    ("Remove swatch", "删除色样"),
    ("Range", "范围"),

    // ── Develop · Crop + Lens ────────────────────────────────────────────────
    ("Crop", "裁剪"),
    ("Enter crop", "进入裁剪"),
    ("Straighten (°)", "拉直 (°)"),
    ("Once in (R): drag corner/edge handles to resize, drag inside to move, drag OUTSIDE the box (or the canvas border while the box is full-frame) to rotate-straighten; arrows nudge the box, Enter commits; preview, export and XMP all match. Straighten auto-crops the black corners.",
        "进入后（R）：拖角/边把手调整大小、框内拖动移动、框外（满幅时沿画布边缘）拖动旋转拉直；方向键微移裁剪框，Enter 提交；预览、导出与 XMP 三者一致。拉直会自动裁掉黑边。"),
    ("Lens", "镜头"),
    ("Profile corrections (from camera metadata)", "机内镜头校正（相机元数据）"),
    ("Vignetting", "暗角校正"),
    ("Chromatic aberration", "色差校正"),
    ("The camera's own falloff map for this shot, applied in linear light",
        "相机为这张照片记录的暗角衰减曲线，按线性光增益应用"),
    ("The camera's own geometric correction; masks and crop follow the corrected frame",
        "相机自带的几何畸变校正；蒙版与裁剪跟随校正后的画面"),
    ("Per-channel radius correction: removes red/blue colour fringing at edges",
        "分通道半径校正：去除边缘的红/蓝色边"),
    ("No in-camera lens correction data in this file", "此文件不含机内镜头校正数据"),
    ("This card's pixels are an AI image — the camera's lens corrections are not applied to it",
        "这个变体的像素是 AI 生成的图——不再套用相机的镜头校正"),
    // R25 B2: was ("Vignette", "暗角"). The Effects section now carries
    // Lightroom's POST-CROP vignette, so the bare word named two different
    // operators in two sections — a collision, renamed at the source rather
    // than disambiguated in one place and left ambiguous in the other.
    ("Lens vignetting", "镜头暗角"),
    ("Midpoint", "中点"),
    ("Distortion", "畸变"),
    // R25 B3 — the manual CA pair (RENDERED here) and the carried half of the
    // same panel. 「自动横向色差」 would be the literal gloss, but 横 (U+6A2A)
    // is outside the embedded font subset.
    ("Chromatic aberration (manual)", "手动色差"),
    ("Red / cyan", "红 / 青"),
    ("Blue / yellow", "蓝 / 黄"),
    ("Auto lateral CA", "自动色差校正"),
    ("Defringe", "去边"),
    // The six de-fringe controls. 「紫 · …」/「绿 · …」 keeps Adobe's two
    // colour groups visible in one column without a caption per group, and
    // the bare 「强度」 stays reserved for mask strength.
    ("Purple amount", "紫 · 强度"),
    ("Purple hue low", "紫 · 色相下限"),
    ("Purple hue high", "紫 · 色相上限"),
    ("Green amount", "绿 · 强度"),
    ("Green hue low", "绿 · 色相下限"),
    ("Green hue high", "绿 · 色相上限"),
    // R25 B3: the tail of this line used to promise 「De-fringe in a later
    // batch」 / 「去紫边留待后续批次」. The batch is this one — de-fringe now
    // round-trips, so the sentence states what it actually does instead of
    // when it might arrive.
    ("Vignette: positive brightens the corners (compensates falloff), negative darkens; a radial gain in linear light. Distortion: positive fixes barrel (wide-angle bulge), negative fixes pincushion (tele pinch); auto-scales to fill the frame, and masks / brush still position on the corrected image. Preview / export / XMP match. Manual CA, the auto-CA switch and de-fringe all render here too.",
        "暗角：正值提亮四角（补偿衰减），负值压暗；在线性光下的径向增益。畸变：正值修桶形（广角外凸），负值修枕形（长焦内缩）；自动缩放填满画幅，蒙版/画笔仍按校正后的图像定位。预览/导出/XMP 一致。手动色差、自动色差校正与去边本机也全部渲染。"),
    // v1.5.0 — the lens block renders now (`render/lens.rs`), so the two
    // tooltips that used to say "carried, not rendered" say what the control
    // does instead.
    ("Measures this frame's own red/blue misalignment and adds the answer to the manual pair above.",
        "测量本张画面的红/蓝偏移，并把结果叠加到上面的手动数值上。"),
    ("A hue window corrects nothing until its Amount is above 0.",
        "在对应的强度大于 0 之前，色相范围本身不做任何校正。"),
    // v1.5.0 F5 — the lens PROFILE's two strengths. 「暗角」 is already the
    // word this panel uses for the manual slider, so these two are qualified
    // by the group label above them the way the Effects section's Midpoint is.
    ("Profile correction strength", "配置文件校正强度"),
    ("Distortion amount", "畸变强度"),
    ("Vignetting amount", "暗角强度"),
    ("100 = exactly what the profile says; 0 switches that component off.",
        "100 = 完全按配置文件；0 = 关掉该项校正。"),
    // CROP_ASPECTS display names (ratio values are not localized).
    ("Free", "自由"),
    ("Original", "原始"),

    // ── Develop · Effects (R25 B2 — the nine CarriedOnly globals) ────────────
    // Every label is QUALIFIED on purpose: the bare 「Amount」/「Style」/
    // 「Detail」 keys already exist (mask strength, the AI style library, the
    // Detail section title) and reusing one would translate two unrelated
    // controls with one word. 「胶片噪点」/「噪点密度」 rather than 颗粒/粗糙:
    // those four hanzi are outside the embedded font subset, and the Chinese
    // UI must not depend on the machine having a CJK font.
    ("Effects", "效果"),
    ("Post-crop vignetting", "裁剪后暗角"),
    ("Vignette amount", "暗角数量"),
    ("Vignette roundness", "暗角圆度"),
    ("Vignette feather", "暗角羽化"),
    ("Vignette highlights", "暗角高光"),
    ("Vignette style", "暗角样式"),
    ("Grain", "胶片噪点"),
    ("Grain amount", "噪点数量"),
    ("Grain size", "噪点大小"),
    ("Grain roughness", "噪点密度"),
    ("Carried to Lightroom, not rendered here", "本机不渲染，仅随 XMP 带出"),

    // ── Develop · Transform + camera profile (R25 B4 — Tier::PassThrough) ────
    // A READ-ONLY section: these nine crs properties are carried between the
    // sidecar and recipe.json verbatim and never interpreted, so there is
    // nothing here to offer a slider for. The Perspective group's caption is
    // QUALIFIED («Perspective correction»); the profile's row names itself, so
    // it carries no caption over it. 「变换」 alone, without an English word
    // beside it: this is a read-out, not one of the develop sections whose
    // headings carry both (「校准 · Calibration」 below is one of those).
    ("Transform", "变换"),
    // 「相机」, not 「镜头」: this is `crs:CameraProfile`, the colour profile
    // the photographer picked in Lightroom's own profile browser. The
    // 「镜头配置文件」 entry further down is a different thing entirely — the
    // LENS correction profile the engine applies from camera metadata — and
    // the two had the same Chinese name, which pointed the user at the wrong
    // panel to go looking for either.
    ("Camera profile", "相机配置文件"),
    // v1.5.0 F7 — the creative profile `crs:Look` names, beside the camera
    // profile it sits on. 「创意」 is Adobe's own Chinese word for this
    // family of profiles, so the panel and Lightroom agree.
    ("Creative profile", "创意配置文件"),
    // v1.17.0 — a Look is colour data: its creative colour table renders
    // when Camera Raw's install carries it (read and checked against its id,
    // never bundled); its baked tone curve and sliders never do.
    ("Its baked tone curve and sliders do not render",
        "它烘焙的色调曲线与滑杆不会渲染"),
    ("Its creative colour table renders; its baked tone curve and sliders do not",
        "它的创意色彩表会渲染；它烘焙的色调曲线与滑杆不会"),
    ("Neither its creative colour table nor its baked tone curve and sliders render",
        "它的创意色彩表与烘焙的色调曲线、滑杆都不会渲染"),
    ("Carried through to the sidecar unchanged; AutoShade never interprets these",
        "原样带出到边车文件；AutoShade 从不解读这些值"),
    // v1.5.0 F6 — the Transform panel RENDERS now, so the section holds real
    // controls instead of a read-out. 「自动校正」 for Upright: Lightroom
    // leaves the word untranslated, which names nothing to someone who has not
    // met it, and the mode IS an automatic perspective correction.
    ("Upright", "自动校正"),
    ("Off", "关"),
    ("Auto", "自动"),
    // 「校平」, not 「水平」: the HORIZONTAL slider below is 「水平」, and the two
    // are different controls — one levels the frame, one keystones it sideways.
    ("Level", "校平"),
    ("Vertical", "垂直"),
    ("Full", "完全"),
    ("Guided", "引导"),
    ("Horizontal", "水平"),
    // DEGREES, unlike its neighbours' -100..100 — the unit is in the label
    // because a number read in the wrong unit is the quiet kind of mistake.
    ("Rotate (°)", "旋转（°）"),
    // 「变换缩放」, not 「缩放」: the crop section has its own scale and this one
    // lives inside the transform.
    ("Transform scale", "变换缩放"),
    ("Aspect", "宽高比"),
    ("X offset", "X 偏移"),
    ("Y offset", "Y 偏移"),
    ("Constrain crop", "约束裁切"),
    ("Shrink the crop until it lies inside the warped frame instead of showing the empty corners",
        "收缩裁切框直到它落在变形后的画面内，而不是显示空角"),
    ("Rendering the matrix Lightroom solved for this photo",
        "正在渲染 Lightroom 为本照片解算的结果"),
    ("Guided needs the guides drawn in Lightroom; only the matrix it wrote can be rendered",
        "引导模式需要在 Lightroom 里绘制导线，只能渲染它已写入的结果"),
    ("Lightroom solved no matrix for this photo, so AutoShade solves it from the picture's own lines",
        "Lightroom 未为本照片解算，AutoShade 从画面的线条自行解算"),
    ("One projective map, after the lens correction and before the straighten. Preview / export / XMP match. Upright renders the matrix Lightroom published when there is one; the sliders were measured against Lightroom's own exports. A keystone frames a little differently — Lightroom also stretches that axis, by an amount its lens sets.",
        "一个投影映射，在镜头校正之后、拉直之前。预览 / 导出 / XMP 一致。自动校正有 Lightroom 给出的结果时就用它；滑杆已按 Lightroom 的实际导出测定。梯形校正的取景会略有不同——Lightroom 还会沿该方向拉伸，幅度由镜头决定。"),
    ("Upright solver bookkeeping", "自动校正求解器的记录"),

    // ── Develop · Calibration (v1.5.0) ───────────────────────────────────────
    // Lightroom's Calibration panel, RENDERED since v1.5.0 (it never was a
    // pass-through block: R25 listed seven `CameraCalibration*` keys Lightroom
    // does not write). A real develop section now, so the house 「中文 ·
    // English」 heading — and the bare 「校准」 that the heading used to be
    // reads, in this app's own prose, as the camera curve a delivery applies.
    ("Calibration", "校准"),
    ("Red primary", "红原色"),
    ("Green primary", "绿原色"),
    ("Blue primary", "蓝原色"),
    // v1.5.0 F8 — HDR edit mode and the SDR rendition it publishes through.
    ("HDR & SDR", "HDR 与 SDR"),
    ("HDR edit mode", "HDR 编辑模式"),
    ("Headroom (stops)", "高光余量（档）"),
    ("SDR rendition", "SDR 呈现"),
    ("renders only in HDR mode", "只在 HDR 模式下渲染"),
    (
        "This photograph was edited above diffuse white. Every file this program writes is SDR, so the rendition below is what gets published.",
        "这张照片在白点之上还有可用范围。本程序写出的每个文件都是 SDR，所以真正发布的是下面这套呈现。",
    ),
    ("Blend", "混合"),
    ("Brightness", "亮度"),

    // ── Develop · Local Masks (add + AI segmentation) ────────────────────────
    ("Local Masks ({n})", "局部蒙版 ({n})"),
    ("＋ Linear", "＋ 线性"),
    ("Drag on the image: start = fully-applied side, end = unaffected side (Shift = horizontal/vertical)",
        "在图上拖拽：起点=完全应用侧，终点=不受影响侧（Shift = 水平/垂直锁定）"),
    ("Drag on the image to draw a linear gradient (start fully applied → end unaffected; Shift = axis lock)",
        "在图上拖拽画线性渐变（起点完全应用 → 终点不受影响；Shift = 锁轴）"),
    ("Drag on the image to draw an elliptical area", "在图上拖拽画一个椭圆区域"),
    ("Drag on the image to draw a radial (elliptical) area", "在图上拖拽画径向（椭圆）区域"),
    ("Drag to reorder", "拖动重新排序"),
    ("🤖 Select subject", "🤖 选主体"),
    // R29 B4: the subject backend became BiRefNet (user ruling, 2026-08-21).
    // Three facts the photographer acts on BEFORE clicking, so all three ride
    // in the tooltip: the new dependencies, the 444 MB first run, and the
    // fallback — a machine without torchvision still gets a mask, just U²-Net's
    // softer one, and 「it worked, but which model drew it」 is not a question
    // the product may leave unanswered.
    ("BiRefNet salient-subject segmentation → bitmap mask (Python helper: pip install torchvision timm einops; first run auto-downloads a ~444MB model; without them it falls back to U²-Net / pip install rembg, whose edges are softer)",
        "BiRefNet 显著主体分割 → 位图蒙版（Python 配套脚本：pip install torchvision timm einops；首次运行自动下载约 444MB 模型；未安装这些依赖时回退到 U²-Net / pip install rembg，边缘更模糊）"),
    ("🤖 Select sky", "🤖 选天空"),
    // R27 Batch-4: the model NAME and its download size both changed with the
    // licence fix (SegFormer-B0's weights are "research or evaluation purposes
    // only"; OneFormer Swin-L is MIT). 14 MB -> 880 MB is a number the user
    // acts on before clicking, so the tooltip has to carry the real one.
    ("OneFormer-ADE20K sky segmentation → bitmap mask (Python helper: pip install transformers; first run auto-downloads a ~880MB model)",
        "OneFormer-ADE20K 天空分割 → 位图蒙版（Python 配套脚本：pip install transformers；首次运行自动下载约 880MB 模型）"),
    ("This feature needs AutoShade's Python helper, which this download does not include. Install the full package, or (advanced) set AUTOSHADE_SEGMENT_SCRIPT to the path of segment.py",
        "此功能需要 AutoShade 的 Python 配套脚本，当前安装包未包含。请安装完整版，或（高级）把 AUTOSHADE_SEGMENT_SCRIPT 设为 segment.py 的路径"),

    // ── Develop · selected-mask controls ─────────────────────────────────────
    ("Name", "名称"),
    ("↻ Redraw", "↻ 重画"),
    ("Re-drag this mask's area on the image", "在图上重新拖拽这个蒙版的范围"),
    // R22 #16: was 「Overlay」/「叠加」, sitting between 「↻ Redraw」 and the ⬆/⬇
    // order buttons — a row of per-mask verbs, so the label read as per-mask
    // state. The flag is the O key's ONE view switch (canvas.rs
    // refresh_mask_overlay draws whichever mask is hovered-or-selected), and the
    // EN label now matches the F1 sheet's wording for that key.
    ("Show mask overlay", "显示蒙版叠加"),
    ("One view switch shared by every mask (shortcut O): shows the hovered-or-selected mask's actual coverage as a red semi-transparent overlay (geometry × range × strength)",
        "所有蒙版共用的一个显示开关（快捷键 O）：用红色半透明显示当前悬停或选中蒙版的实际作用范围（几何×范围×强度）"),
    ("Move up (renders earlier)", "上移（更早渲染）"),
    ("Move down (renders later)", "下移（更晚渲染）"),
    ("Invert", "反转"),
    ("Edge feather", "边缘羽化"),
    ("Flip", "内外翻转"),
    ("Swap which side of the ellipse the adjustment affects (composes with Invert)",
        "对调椭圆内外的作用侧（与反转 Invert 叠加生效）"),
    ("Range mask", "范围蒙版"),
    ("Luminance range", "亮度范围"),
    ("Color range", "颜色范围"),
    ("Ordered bounds", "有序边界"),
    ("None", "无"),
    ("Color", "颜色"),
    ("Color range: click the color to pick in the image", "颜色范围：点击图中要选取的颜色"),
    ("Lum. low", "亮度下限 Lo"),
    ("Lum. high", "亮度上限 Hi"),
    ("Feather", "羽化"),
    ("💧 Sample", "💧 取样"),
    ("Click the color to pick in the image (the same color at other brightnesses is also selected; clicking this button again cancels sampling)",
        "在图上点击要选取的颜色（亮暗不同的同色也会被选中；再点一次此按钮取消取样）"),
    ("Tolerance", "容差 Tolerance"),
    ("Amount", "强度"),
    ("Texture", "纹理"),
    ("Lightroom-style local adjustments: add a gradient to darken the sky, a radial to brighten the subject. AI Analyze also writes to this list.",
        "像 Lightroom 的局部调整：加一个渐变压暗天空、径向提亮主体。AI Analyze 也会写到同一列表。"),
    // R22-5 (#10): the selected mask's sliders in Lightroom's three groups.
    // 「Detail」/「Color」 reuse the panel-section entries above.
    ("Tone", "明暗"),
    // R25 P6: the fourth group under those three — the mask's own point
    // curves. SINGULAR, and deliberately not the 「Curves」 of the global
    // section above (「曲线 · Curves」): two captions reading the same word in
    // one scrolled panel is how a user edits the wrong curve.
    ("Curve", "曲线"),
    ("Select a mask above to edit its adjustments", "选中上面任一蒙版即可编辑它的调整"),
    ("A RELATIVE warm/cool shift (±100) around a fixed 5500 K anchor, not absolute Kelvin: this value renders like ≈ {k} K. The global 「Temp (K)」 is absolute and anchored at this photo's as-shot value — a different axis.",
        "相对冷暖偏移（±100），以固定 5500 K 为基准，不是绝对色温：当前值渲染起来约等于 {k} K。全局「色温 (K)」是绝对值、以本张照片的拍摄色温为基准——两者不是同一条轴。"),
    ("A RELATIVE green/magenta shift (±100) inside the mask — positive goes magenta. Unlike the global 「Tint」 it is not solved against the photo's as-shot tint.",
        "蒙版内的相对绿/洋红偏移（±100），正值偏洋红。它不像全局「色调」那样按拍摄色调解算。"),
    ("carries reverse-fit recolour (written to XMP as Temp/Tint)", "含反推重上色（XMP 里写成色温/色调）"),
    ("↺ Clear", "↺ 清除"),
    ("Drop this mask's per-channel recolour gains (one Ctrl+Z to undo)",
        "清除这个蒙版的分通道重上色增益（一步 Ctrl+Z 可撤销）"),

    // ── Develop · Versions ───────────────────────────────────────────────────
    ("Versions ({n})", "版本 ({n})"),
    ("＋ Save as version", "＋ 存为版本"),
    ("A version is a saved copy of the current adjustments — load it back whenever you like.",
        "版本就是把当前这组调整存一份，之后随时可以载回。"),
    ("Save this variant's current adjustments as a numbered version. Ctrl+S saves the whole photo.",
        "把当前变体的这组调整存成一个带编号的版本。Ctrl+S 保存的是整张照片。"),
    ("Load", "载入"),
    ("Replace the current adjustments with this version (one Ctrl+Z undoes it)",
        "用这个版本替换当前的调整（按一次 Ctrl+Z 可撤销）"),
    ("Delete this version — it cannot be brought back", "删除这个版本——删了就找不回来"),
    // R24-2: version names + provenance (.version-meta.json)
    ("Name…", "起名…"),
    ("Name this version", "给这个版本起名"),
    ("from {kind}", "来自 {kind}"),
    ("auto-archived", "自动存档"),
    ("Only versions saved from this variant", "只看当前变体存的版本"),
    ("Show only the versions saved from the variant you are on. Versions that did not record where they came from are hidden while this is ticked.",
        "只显示从当前变体存下的版本。没有记下出处的旧版本，勾选时也会隐藏。"),
    ("{n} hidden — saved from another variant", "已隐藏 {n} 个（来自其他变体）"),
    ("A pristine ✨ AI generated card has no adjustments to save as a version — move a slider to start an ✎ Edited AI image card, or run 「Reverse-fit」",
        "原样的「✨ AI 生成」变体没有可存成版本的调整——动一下滑杆就会开出「✎ 生图编辑」变体，或者跑「反推」"),
    ("Renaming v{n} failed: {err}", "v{n} 改名失败：{err}"),
    // R24-3: loading a snapshot TAKEN on a generated card onto a parametric
    // canvas — the snapshot carries no camera base look, so one is stamped.
    ("this version was saved on a generated variant, whose look lives in its pixels — the photo's own camera base look was applied so it renders on the negative",
        "这个版本存自 AI 生成变体，效果在像素里——已补上本照片自己的相机基础色调，让它在底片上正常渲染"),

    // ── Develop · export bar sliders (in update()) ───────────────────────────
    ("Output sharpening", "输出锐化"),
    ("JPEG quality", "JPEG 质量"),

    // ── Develop · tone curve (curve_editor) ──────────────────────────────────
    ("Master", "主"),
    ("Clear the current channel's curve", "清空当前通道曲线"),

    // ── Develop · histogram + clipping triangles (histogram_ui) ──────────────
    ("shadow crush", "阴影死黑"),
    ("highlight clip", "高光溢出"),
    ("{what}: {chan} channel(s) — click to toggle clipping warning (J)",
        "{what}：{chan} 通道 — 点击切换削波警告 (J)"),
    ("{what} indicator (clean) — click to toggle clipping warning (J)",
        "{what}指示（干净）— 点击切换削波警告 (J)"),

    // ── Canvas · mode hints + zoom / clip / preview-edge (after_view) ────────
    ("Before (source) — release B to return to editing", "Before (source) — 松开 B 回到编辑"),
    ("Before (source) — press \\ again (or Esc) to return to editing",
        "Before (source) — 再按一次 \\（或 Esc）回到编辑"),
    ("After — drag a box = local AI · scroll to zoom · space/middle-drag to pan · hold B to compare",
        "After — 拖框=局部AI · 滚轮缩放 · 空格/中键平移 · 按住B对比"),
    ("Preview pixels 1:1 (double-click the image to toggle; key: 1)", "预览像素 1:1（双击图片可切换；快捷键 1）"),
    ("Fit the whole image to the canvas (double-click the image to toggle; key: 0)", "整图适配画布（双击图片可切换；快捷键 0）"),
    ("Fit", "适配"),
    ("Fit ↔ 1:1", "适配 ↔ 1:1"),
    ("Clipping warning (J): red = highlight clip, blue = shadow crush (judged on export pixels)",
        "削波警告 (J)：红 = 高光溢出，蓝 = 阴影死黑（按导出像素判定）"),
    ("1280px · fluid", "1280px 流畅"),
    ("4096px · inspect", "4096px 检查"),
    ("Working preview resolution: 1280 is smoothest on the sliders; 2560/4096 for 1:1 focus/noise checks (slower on every adjustment)",
        "工作预览分辨率：1280 滑杆最流畅；2560/4096 供 1:1 查合焦/噪点（每次调整更慢）"),

    // ── Develop · variant strip (variant_strip) ──────────────────────────────
    // Variants = 变体 (independent renditions), Versions = 版本 (parameter
    // snapshots). One ZH word for both made "删除此版本" ambiguous between
    // two different destructive actions.
    ("Variants", "变体"),
    ("Click to switch to this variant (lossless); Ctrl+S saves every card for this photo",
        "点击切换到此变体（无损）；Ctrl+S 会保存此照片的所有变体"),
    ("Delete this variant", "删除此变体"),
    // R24-3: the card's own name (the strip is where the cards live, so the
    // rename box lives there too) — 「Name」/「Name…」 reuse the mask panel's.
    ("Name this variant", "给这个变体起个名字"),
    // R24-3 (#7) 「apply to Original」. The two concepts stay apart: this
    // overwrites the ▣ Original CARD's parameters, and Ctrl+S is what makes
    // that card's develop the photo's saved develop.
    ("Copy this variant's develop onto the ▣ Original card — its baked pixels and this card both stay. One Ctrl+Z undoes it; Ctrl+S then saves it as this photo's develop",
        "把这个变体的显影参数复制到「▣ 原片」变体——它的烘焙像素和本变体都保留。一步 Ctrl+Z 可撤销；再按 Ctrl+S 才存为本照片的显影"),
    ("A generated variant's look lives in its pixels — there are no develop parameters to copy onto the ▣ Original card; run 「Reverse-fit」 first",
        "AI 生成变体的效果在像素里——没有可复制到「▣ 原片」变体的显影参数；请先跑「反推」"),
    ("This ✎ card's develop is tuned over AI-generated pixels — on the ▣ Original card those sliders would land on the source frame; run 「Reverse-fit」 on the ✨ card first",
        "这个「✎」变体的显影是在 AI 生成像素上调的——复制到「▣ 原片」会把这些滑杆套到原始画面上；请先在「✨」变体上跑「反推」"),
    ("this photo's strip holds no ▣ Original card to apply onto",
        "这张照片的变体里没有「▣ 原片」可以覆盖"),
    ("「{name}」 copied onto the ▣ Original card (its pixels are untouched) — Ctrl+Z undoes it; Ctrl+S then saves it as this photo's develop",
        "「{name}」已复制到「▣ 原片」变体（像素未动）——Ctrl+Z 可撤销；再按 Ctrl+S 才存为本照片的显影"),
    // R24-4: the strip's ✕ arms before it fires — a deleted card cannot be
    // brought back, which is exactly what the version registry does NOT say
    // about a deleted number.
    ("Delete variant「{name}」? Click ✕ again to confirm — a deleted variant cannot be brought back (Ctrl+Z does not cross variants)",
        "删除变体「{name}」？再点一次 ✕ 才会删除——删掉的变体无法找回（Ctrl+Z 只在同一变体内有效）"),
    ("Click again to delete this variant — it cannot be brought back (Ctrl+Z does not cross variants)",
        "再点一次就删除此变体——删掉无法找回（Ctrl+Z 只在同一变体内有效）"),

    // ── The two layers of a card's develop (layers.rs, v1.19.4) ──────────────
    ("Manual layer", "手动层"),
    ("Base layer", "底层"),
    ("Adjustments here apply to the finished picture, over the base layer.",
        "这里的调整作用在成片上，盖在底层之上。"),
    ("You are adjusting the base layer. The manual layer still applies on top.",
        "正在调整底层，手动层仍盖在上面。"),
    ("Edit on top of this look", "在成片上继续调"),
    ("Moves the current develop into a base layer and starts an empty manual layer over it. The picture does not change.",
        "把现在的显影放进底层，上面新开一个空的手动层。画面不变。"),
    ("Wait for the running job to finish before switching between the manual layer and the base layer.",
        "等正在进行的任务结束后再切换手动层和底层。"),
    ("Wait for the running job to finish first.", "请等正在进行的任务结束。"),

    // ── Toolbar · top row (update()) ─────────────────────────────────────────
    ("Batch {done}/{total}", "批量 {done}/{total}"),
    ("Open photo…", "打开照片…"),
    ("Ctrl+O · or drag a file into the window", "Ctrl+O · 或直接拖拽进窗口"),
    ("Reset", "重置"),
    ("Back to this photo's fresh-open look: sliders neutral on the camera's own default colour and tone, like the in-camera JPEG (one undo brings it back)", "回到本照片刚打开的状态：全部滑杆归中性、保留相机自带的默认色调（接近机内 JPEG）（一步撤销可回来）"),
    // v1.19.4: on a two-layer card the button names the layer it resets.
    ("Reset manual layer", "重置手动层"),
    ("Takes every adjustment off the manual layer; the base layer stays as it is, and so do the crop, the grain and the other whole-photo settings (one undo brings it back)",
        "清空手动层的全部调整，底层保持不变，裁剪、颗粒等整张照片的设置也不变（一步撤销可回来）"),
    ("Reset base layer", "重置底层"),
    ("Takes the base layer back to this photo's fresh-open look; the crop, the fill layers and the other whole-photo settings are cleared too. The manual layer still applies on top, and a turn of the photo stays (one undo brings it back)",
        "底层回到本照片刚打开的状态，裁剪、填充图层等整张照片的设置一并清除；手动层仍盖在上面，照片的旋转也保留（一步撤销可回来）"),
    ("saved before this version's starting look — renders as originally tuned; Reset switches to the photo's fresh starting look", "此存档保存于当前起点外观之前——按原样渲染；「重置」可切换到本照片新的起点外观"),
    ("saved before this version's starting look — renders as originally tuned; Reset base layer switches to the photo's fresh starting look", "此存档保存于当前起点外观之前——按原样渲染；「重置底层」可切换到本照片新的起点外观"),
    ("the canvas could not be developed under this photo's camera profile ({err})", "画布无法按本照片的相机配置文件渲染（{err}）"),
    ("↶ Undo", "↶ 撤销"),
    ("↷ Redo", "↷ 重做"),

    // ── toolbar · manual 90° rotation (R27) ─────────────────────────────────
    ("⭯ Turn left", "⭯ 左转"),
    ("⭮ Turn right", "⭮ 右转"),
    // The zh side deliberately says 「向左/右转 90 度」 rather than
    // 「逆/顺时针转四分之一圈」: 逆 圈 命 落 are NOT in the shipped font subset
    // (checked with scripts/subset_gui_fonts.py --check), and rewriting the
    // sentence is the standing alternative to regenerating five subsets.
    ("A quarter turn anticlockwise — the crop and every mask turn with it (one undo)",
        "向左转 90 度——裁剪与全部蒙版随之旋转（一步撤销）"),
    ("A quarter turn clockwise — the crop and every mask turn with it (one undo)",
        "向右转 90 度——裁剪与全部蒙版随之旋转（一步撤销）"),
    ("rotation is off while this photo carries rendered pixels (retouch / AI rendition) or a tool is armed — its master raster is a file in the frame it was rendered in; turn first, retouch after",
        "本照片带有已成像的像素（修复 / AI 生成）或有工具处于待用状态时不可旋转——它的主图是一张按成像时画幅写入磁盘的文件；请先旋转，再修复"),
    ("could not turn this photo: {err} — nothing was changed",
        "无法旋转本照片：{err}——未做任何改动"),
    ("this photo is turned, and pixel repairs still work on the un-turned frame — turn it back to 0 first",
        "本照片已旋转，而像素修复仍在未旋转的画幅上工作——请先把旋转转回 0"),
    ("Style", "风格"),

    // ── AI panel · the grade STRENGTH axis (R23-3, feedback #5) ──────────────
    ("Strength", "强度"),

    // ── AI panel · the reverse-fit's OWN strength (user decision 2026-09-12) ──
    ("Reverse-fit strength", "反推强度"),
    // ── AI panel · the reverse-fit's stepped strength (2026-11-10): one
    // control for the budget, the local areas and the paid review.
    ("1 · Light", "1 · 浅"),
    ("2 · Standard", "2 · 标准"),
    ("3 · Strong", "3 · 强"),
    ("4 · Full", "4 · 最强"),
    ("5 · Full + AI review", "5 · 最强＋AI 打分"),
    ("Whole-frame fit at {pct}%", "整幅拟合 {pct}%"),
    ("Whole-frame fit at {pct}% + local areas", "整幅拟合 {pct}%＋局部区域"),
    ("Whole-frame fit at {pct}% + local areas, up to {n} semantic regions",
        "整幅拟合 {pct}%＋局部区域，最多 {n} 个语义区域"),
    (" + AI review, retry once · up to two AI calls",
        "＋AI 打分、可重试一次 · 最多两次 AI 调用"),
    ("How far the reverse-fit goes. Each step keeps everything the one before turns on. A higher strength lets the fit move sliders further on weak evidence; from 85% such moves are flagged in the notes instead of withheld.",
        "反推走多远。每一档都包含前一档打开的全部内容。强度越高，证据不足时反推可以把滑杆推得越远；从 85% 起，这些移动会在说明里标出，而不是被扣下。"),
    ("Local areas: after the whole-frame fit, extra masks are tried where the photo differs region by region (the sky, bright and dark ranges, tiles of a 4×4 grid); each is kept only if it brings the result closer without making any area worse. Sky masks go to Lightroom as its own Select Sky; masks Lightroom cannot hold are named when you save. Needs Python with transformers and torch; without them only the tonal ranges are tried. Four semantic regions cost one more OneFormer pass per frame.",
        "局部区域：整幅拟合之后，再在照片各区域不同的地方尝试局部蒙版（天空、明暗范围、4×4 网格里的块）；每个蒙版只在让结果更接近、且不让任何区域变差时才保留。天空蒙版以 Lightroom 自己的「选择天空」写出；Lightroom 放不下的蒙版在保存时列出。需要装有 transformers 与 torch 的 Python；没有时只尝试明暗范围。四个语义区域每帧多跑一次 OneFormer。"),
    ("AI review (step 5): before saving, the analysis model scores how well the fitted render matches the target; if it suggests a fix, the fit tries it once and keeps whichever scores higher. Needs the analysis model; the save waits for it and there is no cancel.",
        "AI 打分（第 5 档）：保存前先让分析模型给拟合渲染与目标的匹配度打分；若打分给出改进建议，就按它试一次，保留分数更高的那个。需分析模型；保存要等它返回，没有取消。"),
    ("Pick plug-ins automatically", "自动选用插件"),
    ("The fit switches a plug-in on by itself when the target is this photo with that light on it. It tries every installed plug-in, the ones made in the Workshop included; one you switched off on this photo stays off. With this off, the fit uses only the plug-ins that are switched on.",
        "目标图就是这张照片加上某个插件的光时，反推会自己打开那个插件。所有装好的插件都会试，在工坊里做的也算；你在这张照片上关掉的插件不会再被打开。不勾选时，反推只用已经打开的插件。"),
    ("Double-click to reset to 2 · Standard.", "双击复位到「2 · 标准」。"),
    (" Uses the Reverse-fit strength step above: its budget and the passes it turns on.",
        "使用上方「反推强度」的档位：它的预算和它打开的各项拟合。"),
    (" · it suggests: {hint}", " · 它的建议：{hint}"),
    ("Reverse-fit strength {step}: {what} — set in the AI panel's reverse-fit fold",
        "反推强度 {step}：{what} ——在 AI 面板的「反推配方」一栏里设置"),
    ("Turn it back on at the foot of the AI panel's 「Generate whole image」 fold: 「Ask after each AI generation」",
        "可在 AI 面板「AI 生成出片」一栏的底部重新打开：「每次 AI 生成后询问」"),

    // ── AI panel · reference libraries (R23-2 feedback #6; R30 ladder) ───────
    ("⚠ no library", "⚠ 未建库"),
    ("Style is at 0%: the analysis reads no library", "风格为 0%：AI 分析不读任何库"),
    ("Library file: {path}", "库文件：{path}"),
    ("built {hours}h ago", "{hours} 小时前建库"),
    ("built {days}d ago", "{days} 天前建库"),
    ("🗂 Pick folder…", "🗂 选择文件夹…"),
    ("building…", "构建中…"),
    ("🔄 Build / rebuild", "🔄 构建 / 重建"),
    ("Pick a folder first", "请先选择文件夹"),
    ("{stage}: {done} / {total} photos", "{stage}：{done} / {total} 张"),
    ("Building the style library… {stage}: {done} / {total} photos", "正在构建风格参考库…{stage}：{done} / {total} 张"),
    ("Before/After side by side", "原图/成片并排"),
    ("⬛ Single", "⬛ 单图"),
    ("The edit fills the canvas; hold B to quickly compare the original", "编辑图占满画布；按住 B 快速对比原图"),
    ("Settings · AI provider / model / API key", "设置 · AI 提供方 / 模型 / API 密钥"),
    ("Settings", "设置"),
    ("Keyboard shortcuts (F1 / ?)", "快捷键速查（F1 / ?）"),

    // ── Toolbar · export bar (update()) ──────────────────────────────────────
    ("e.g. warmer and moodier, lift the shadows", "例如：更暖更有氛围，提亮阴影"),
    ("16-bit TIFF", "16 位 TIFF"),
    ("Long edge", "长边"),
    ("Original size", "原尺寸"),
    ("Colour space", "色彩空间"),
    ("sRGB (universal)", "sRGB（通用）"),
    ("Display P3 (wide-gamut screens)", "Display P3（广色域屏）"),
    ("Adobe RGB (print)", "Adobe RGB（印刷）"),
    ("AI Denoise", "AI 降噪"), // the export_summary chip, not a control label
    // R22 #16: was 「🤖 AI Denoise」 — byte-identical to the Detail section's
    // active verb once both wore the 🤖 prefix. 「on export」 / 「now」 is the real
    // difference (this one waits for a full-resolution delivery; that one bakes
    // the current variant immediately). ZH deliberately keeps this block's 降噪
    // (shared with the 「Noise Reduction」 slider and the render status line) and
    // the on-canvas block's 去噪 — the two words separate the two timings for a
    // ZH reader exactly as 「on export」/「now」 do for an EN one.
    ("🤖 AI Denoise on export", "🤖 导出时 AI 降噪"),
    // R22-7 retired 「Download…」 and its hover: the button was start_render_to
    // with a dialog-supplied path, which is now the Destination setting's
    // 「Ask every time」 value and the split button's ▾ half.
    ("Destination", "目标位置"),
    // R24-5 M8: the destination used to be the literal 「./out folder」. The
    // folder is a SETTING now (config::delivery_root), so the label names the
    // role and the resolved absolute path is echoed beside it. 「成片」 is the
    // word serve.rs's own status route already uses for this folder (成片库),
    // and every glyph is in the shipped CJK subset (投递 is not).
    ("Delivery folder", "成片文件夹"),
    // The Settings row that MOVES that folder (M8). Every glyph here was
    // checked against the shipped CJK subset before it was written — the
    // whole-chain font gate (`embedded_fonts_cover_every_ui_symbol`) is what
    // catches a 「递」 that would render as tofu.
    // Since the 2026-11-17 Settings pages the delivery folder sits ABOVE the
    // develop store on the Folders page, so the two cross-references flipped.
    ("Where finished files land: exports and the extracted style prompt — for this window, the CLI, the web surface and batch renders alike. Blank = the default ./out beside the working directory. Saved develops and the pixel masters cards are built on are NOT here (see 「Develop store」 below), so cleaning this folder never breaks a card.",
        "成品文件的去处：导出、提取出的风格提示词 —— 本窗口、CLI、网页端和批量渲染共用同一个。留空 = 默认的 ./out（相对于启动目录）。已保存的显影和变体所用的像素母版都不在这里（见下方「显影库」），所以清理这个文件夹不会影响任何变体。"),
    ("Pixel masters", "像素母版"),
    ("The full-resolution images AI denoise, stacking, heal, clone, fill and AI edits produce — the cards built on them read these files. Deleting one breaks its card, so delete the card first. Exports are NOT here (see 「Delivery folder」 above).",
        "AI 降噪、堆栈、修复、仿制、填充和 AI 修改产出的全分辨率图——建在它们上面的变体读的就是这些文件。删掉一个，对应的变体就没法用了，所以请先删变体。导出的成品不在这里（见上方「成片文件夹」）。"),
    ("🗂 Show masters folder", "🗂 打开母版文件夹"),
    ("No master yet — the folder appears with the first AI denoise, stack or retouch",
        "还没有母版——第一次 AI 降噪、堆栈或修饰之后才会出现这个文件夹"),
    // R24 round-end LOW-3: what choosing a folder INSIDE the photo library
    // costs. 「保护」 cannot be spelled here (护 is not in the shipped CJK
    // subset, and neither are 拦 / 防 / 规), so both sentences say the thing
    // itself — the folder stops being 「只读」 — which is also the plainer
    // wording. Every glyph checked against assets/fonts before writing.
    ("Pointing it inside your photo library removes that folder's read-only protection: AutoShade refuses to write beside your originals, but never into its own delivery folder.",
        "把它指向照片库里的文件夹，就等于让那个文件夹不再「只读」：AutoShade 不会在你的原片旁边写文件，但从不拒绝写进自己的成片文件夹。"),
    ("⚠ This folder and the open photo's folder are inside one another — the photo's folder is no longer protected as read-only, so a render can land beside your originals.",
        "⚠ 这个文件夹和当前打开照片所在的文件夹互相包含 —— 那个文件夹不再「只读」，渲染出来的文件会写在你的原片旁边。"),
    ("Browse…", "浏览…"),
    ("Pick the delivery folder", "选择成片文件夹"),
    // The interpreter row (M1-3). 「解释器」 cannot be spelled in the shipped
    // CJK subset (释 is absent, and so are 探 and 系), so the heading names
    // the thing the field actually holds — a path — and the button says what
    // it does rather than 「探测」. Every glyph checked against the subset the
    // font gate enforces before these lines were written.
    ("Python interpreter", "Python 路径"),
    ("Which Python runs the AI sidecars (segmentation, denoise, style). Blank = the platform default. It can only be set here or by the AUTOSHADE_PYTHON environment variable — never by a file that arrives beside your photos.",
        "运行 AI 侧车（分割、降噪、风格）的 Python。留空表示用平台默认值。只能在这里设置，或用 AUTOSHADE_PYTHON 环境变量；随照片一起到来的文件永远不能指定它。"),
    ("Detect", "自动查找"),
    // The models-folder row beside it.
    ("Models folder", "模型文件夹"),
    ("Where the AI models are kept (segmentation, denoise, depth, faces, style). Blank = the AUTOSHADE_WEIGHTS_DIR environment variable if it is set, otherwise the folder shown in the box. It can only be set here or by that environment variable — never by a file that arrives beside your photos.",
        "AI 模型的存放位置（分割、降噪、深度、人脸、风格）。留空表示：设置了 AUTOSHADE_WEIGHTS_DIR 环境变量就用它，否则用框里显示的文件夹。只能在这里设置，或用该环境变量；随照片一起到来的文件永远不能指定它。"),
    ("Pick the models folder", "选择模型文件夹"),
    ("Models already downloaded are not moved: move the folder's contents yourself, or they download again on first use.",
        "已下载的模型不会被移动：请自己把文件夹里的内容移过去，否则首次使用时会重新下载。"),
    ("Look in the standard install locations for a working Python 3",
        "在标准安装位置里找一个能用的 Python 3"),
    ("found {bin}", "已找到 {bin}"),
    ("no Python found in the standard install locations — type the full path above",
        "标准安装位置里没有可用的 Python——请在上面填写完整路径"),
    ("Last used folder", "上次用过的文件夹"),
    ("Ask every time", "每次都问"),
    ("a save dialog opens on every export", "每次导出都会打开保存对话框"),
    ("Export to…", "导出到…"),
    ("Export to a one-off path…", "只把这一次导出写到你选的路径…"),
    ("Pick a path for THIS export only — the Destination setting is left as it is",
        "只为「这一次」导出选路径——不改「目标位置」设置"),
    ("Ctrl+S · save this photo's develop", "Ctrl+S · 保存这张照片的显影"),

    // ── Empty-state landing screen (update()) ────────────────────────────────
    ("AI auto-edit · RAW processing", "AI 自动出片 · RAW 显影"),
    ("Open photo…  (Ctrl+O)", "打开照片…  (Ctrl+O)"),
    ("🗂 Open folder…", "🗂 打开文件夹…"),
    ("or drag a RAW / image straight into the window · drag & drop anywhere",
        "或把 RAW / 图片直接拖进窗口"),

    // ── Variant strip · kind labels + switch status ──────────────────────────
    ("▣ Original", "▣ 原片"),
    ("✨ AI generated", "✨ AI 生成"),
    ("◭ Reverse-fit", "◭ 反推"),
    // 2026-09-13: the immutability rule — a ✨ card never takes an edit; the
    // first one continues on a new ✎ card, said by toast, by the card's
    // hover and once at the door for a strip saved before the split.
    ("✎ Edited AI image", "✎ 生图编辑"),
    ("✨ AI generated stays as generated — your edit continues on a new ✎ Edited AI image card",
        "「✨ AI 生成」保持原样——你的编辑在新开的「✎ 生图编辑」变体上继续"),
    ("A generated image stays as generated: the first edit here continues on a new ✎ Edited AI image card",
        "生图保持原样：在这个变体上做的第一次编辑会转到新开的「✎ 生图编辑」变体上继续"),
    ("This photo's AI image and the edits over it now sit on separate cards (✨ pristine, ✎ your develop) — Ctrl+S saves the strip this way",
        "这张照片的 AI 生图和它上面的编辑已分成两个变体（✨ 原样、✎ 你的显影）——Ctrl+S 会按此保存变体条"),
    ("Switched to variant「{name}」 — variants are independent, switching is lossless",
        "已切到「{name}」变体 — 各变体独立，切换无损"),

    // ── Canvas mask badge + model-picker placeholder ─────────────────────────
    ("▨ Bitmap mask", "▨ 位图蒙版"),
    // R29 Batch-6b. 「本机实测模型」 not 「导入」 on purpose, exactly like the AI
    // badge below: Lightroom's sidecar holds the STROKE and no alpha at all, so
    // what the canvas shows was drawn by our own rasteriser from a measured
    // model of Lightroom's kernel, and the badge has to say so. Every CJK glyph
    // here already occurs elsewhere in the GUI tree — 「实」×8 「测」×3 「模」
    // 「型」「渲」「染」「本」「机」 — so the shipped subset covers it
    // (`python scripts/subset_gui_fonts.py --check`).
    ("▨ Brush mask (drawn from our measured model)", "▨ 画笔蒙版（本机实测模型渲染）"),
    // R27 Batch-5. 「重算」 not 「导入」 on purpose: Lightroom's sidecar holds no
    // raster, so what the canvas shows came from OUR segmenter and the badge
    // has to say so — a photographer looking at a sky selection that looks
    // right must not be left assuming it is Adobe's. Every CJK glyph here is
    // already in the shipped subset (verified against
    // assets/fonts/NotoSansSC-autoshade.ttf): 「本」「机」「重」「算」「非」
    // 「原」「栅」「格」「尚」「由」 all occur elsewhere in this table's font.
    ("▨ AI mask (re-derived locally, not Adobe's raster)",
        "▨ AI 蒙版（本机重算，非 Adobe 原栅格）"),
    ("▨ AI mask (carried, not yet re-derived)", "▨ AI 蒙版（已带走，尚未重算）"),
    ("Re-deriving the AI masks from Lightroom on this computer…", "正在本机重算来自 Lightroom 的 AI 蒙版…"),
    ("Some masks could not be drawn, so they are not applied: {why}", "有些蒙版没能画出来，未生效：{why}"),
    ("Face masks ×{n} outlined on this computer", "人脸蒙版 ×{n} 已在本机勾出"),
    ("Finding the faces… (the first run downloads the models)", "正在找脸…（第一次运行会下载模型）"),
    ("Select…", "选择…"),
    ("or type a custom id", "或输入自定义模型 id"),

    // ── Versions · save / load snapshots (status) ────────────────────────────
    ("Version v{n} saved → {path}", "版本 v{n} 已存 → {path}"),
    ("Save version failed: {err}", "存版本失败: {err}"),
    ("Loaded version v{n} — Ctrl+Z returns to before the load", "已载入版本 v{n} — Ctrl+Z 可回到载入前"),
    ("camera base look re-estimated — this photo was saved by an earlier version, whose estimate of the camera's tone this version replaces", "相机默认色调已重估——这张照片由旧版本保存，其相机默认色调的估计已按本版本重做"),
    ("this photo's saved crop and masks were rotated to match the RAW's EXIF orientation — earlier versions displayed rotated RAWs sideways, so their coordinates were stored against the sideways frame", "本照片存档的裁剪与蒙版已按 RAW 的 EXIF 方向转正——旧版本没有把旋转过的 RAW 转正显示，这些位置便是按未转正的画面记录的"),
    ("this photo's saved crop, masks and retouches were moved by ({dx}, {dy}) px — earlier versions developed this camera's RAWs from the sensor's corner instead of the crop the camera declares, so everything drawn on them sat that far off the picture", "本照片存档的裁剪、蒙版与修饰已平移 ({dx}, {dy}) px——旧版本把这台相机的 RAW 从传感器角落开始显影，而不是从相机声明的裁剪框，画在上面的一切都偏了这么多"),
    ("{n} raster mask file(s) were re-written into the corrected frame; the originals are kept", "{n} 个栅格蒙版文件已按修正后的画面重写；原文件保留"),
    ("this photo's saved geometry could NOT be brought into the corrected frame ({err}) — it is left as saved and will be tried again on the next open", "本照片存档的几何无法换算到修正后的画面（{err}）——保持原样，下次打开时再试"),
    ("busy — the preview-resolution switch was not applied; pick it again when the current task finishes", "忙碌中——预览分辨率切换未生效；当前任务结束后请再选一次"),
    ("preview resolution kept — this retouched canvas has no saved master to re-decode at the new size; save the photo, then switch", "预览分辨率保持不变——修饰后的画布尚无已保存母版可按新尺寸重解码；请先保存照片再切换"),
    ("preview resolution kept — this canvas's retouch master is no longer on disk, so it cannot be re-decoded at the new size", "预览分辨率保持不变——本画布的修饰母版已不在磁盘上，无法按新尺寸重解码"),
    ("preview resolution kept — a generated variant's pixels come from its own render; switch to a source-based variant to work at another resolution", "预览分辨率保持不变——生成变体的像素来自它自己的渲染；请切换到基于源的变体以在其他分辨率下工作"),
    ("Switched to variant「{name}」 — its baked pixels stay at {px}px (their own bake); edits and retouches follow that, not the preview preference", "已切换到变体「{name}」——其烘焙像素保持在 {px}px（各自的烘焙分辨率）；编辑与修饰跟随它，而非预览偏好"),
    ("the canvas pixels stay at {px}px (their own bake) — edits and retouches follow that, not the preview preference", "画布像素保持在 {px}px（各自的烘焙分辨率）——编辑与修饰跟随它，而非预览偏好"),
    ("restored the canvas pixels", "已恢复画布像素"),
    ("variant removed", "变体已删除"),
    (" · restored pixels stay at {px}px (their own bake)", " · 恢复的像素保持在 {px}px（各自的烘焙分辨率）"),
    ("Load v{n} failed: {err}", "载入 v{n} 失败: {err}"),

    // ── Tone curve caption (curve_editor) ────────────────────────────────────
    ("Click to add a point · drag to move · drag outside the box to delete — preview and export match (XMP carries the closest Lightroom form)",
        "点击加点 · 拖动移点 · 拖出框外删点 — 预览与导出一致（XMP 只携带最接近的 Lightroom 形式，Lightroom 中可能有细微差异）"),

    // ── AI segmentation · subject / sky (labels + status) ────────────────────
    ("Subject", "主体"),
    ("Sky", "天空"),
    ("AI「{what}」mask added — adjust its sliders (exposure / contrast / saturation…) to take effect",
        "AI「{what}」蒙版已加入 — 调它的滑杆（曝光/对比/饱和…）即刻生效"),
    // WHICH backend drew it. `--target subject` has two tiers and they are not
    // interchangeable, so the run names itself; the fallback also gets its own
    // sentence below rather than sharing this one.
    (" · drawn by {backend}", " · 由 {backend} 绘制"),
    ("「{what}」was drawn by the U^2-Net FALLBACK, not the pinned BiRefNet — its edges are materially softer and it can invent a subject where there is none. Install torchvision + timm + einops matching your torch to get the pinned model.",
        "「{what}」是 U^2-Net 回退层画的，不是固定版本的 BiRefNet —— 它的边缘明显更糊，也可能在没有主体的画面上编出一个。装上与你 torch 配套的 torchvision + timm + einops 才能用上 BiRefNet。"),
    ("AI segmentation failed", "AI 分割失败"),

    // ── Status bar · open / decode / scan / settings / esc ───────────────────
    ("decoding {path} …", "解码 {path} …"),
    ("scanning {path} …", "扫描 {path} …"),
    ("settings saved — applies to the next AI call (Analyze / Fill / Generate image)", "设置已保存 — 对下一次 AI 调用生效（分析 / 填充 / AI 生成出片）"),
    ("preview develop failed", "预览显影失败"),
    ("ready — adjust sliders or run AI Analyze", "就绪 — 拉滑杆或运行 AI 分析"),
    ("ready — restored saved edits ({kind}); Reset returns to neutral",
        "就绪 — 已恢复保存的编辑（{kind}）；「重置」可回中性"),
    ("ready — restored saved edits ({kind})", "就绪 — 已恢复保存的编辑（{kind}）"),
    ("could not open", "打开失败"),
    ("1 photo — click a thumbnail to open", "1 张照片 — 点击缩略图打开"),
    ("{n} photos — click a thumbnail to open", "{n} 张照片 — 点击缩略图打开"),
    ("scan failed", "扫描失败"),
    ("busy — wait for the current task to finish before opening", "忙 — 等当前任务完成再打开"),
    ("unsupported file type: {path}", "不支持的文件类型: {path}"),
    ("Exited the current tool (Esc)", "已退出当前工具（Esc）"),

    // ── Status bar · AI analyze / render / export / region ───────────────────
    ("analyzing with AI: control edits, measured and dosed on this computer, checked against your instruction — at most {n} analysis-model calls",
        "AI 分析中：修改控件，在本机测量并调整力度，再按你的要求检查——最多 {n} 次分析模型调用"),
    ("adjusting the selected variant with AI: control edits, measured and dosed on this computer — at most {n} analysis-model calls",
        "AI 调整选中变体中：修改控件，在本机测量并调整力度——最多 {n} 次分析模型调用"),
    ("AI develop applied", "AI 显影已应用"),
    ("analyze failed", "分析失败"),
    ("rendering + AI denoise → {path} … (GPU sidecar, can take minutes)",
        "渲染 + AI 降噪 → {path} …（GPU sidecar，可能数分钟）"),
    ("rendering full-resolution → {path} …", "全分辨率渲染 → {path} …"),
    ("exported → {path}", "已导出 → {path}"),
    ("export failed", "导出失败"),
    ("retouch failed", "修饰失败"),
    ("region {w}×{h}% — type a direction, then AI Analyze (click to clear)",
        "选区 {w}×{h}% — 输入方向语后 AI 分析（点击清除）"),

    // ── Status bar · batch render / paste / preview re-decode ────────────────
    // R22-7: the three batch lines carried a hardcoded ./out, which the
    // Destination setting turned into a lie. Start and landing name the root
    // that was ACTUALLY used ({path}, from the outcome's own fact); the
    // per-photo tick drops it — 500 repetitions of one folder name only pushed
    // the counts out of a truncated status line.
    ("Batch-rendering {n} photos → {path} …", "批量渲染 {n} 张 → {path} …"),
    ("batch {n} done → {path}", "批量 {n} 张完成 → {path}"),
    ("Batch: {ok} succeeded, {fail} failed: {detail}", "批量：{ok} 成功、{fail} 失败：{detail}"),
    (" · given a new name so no earlier file was replaced: {list}", " · 换了新名字，没有替换以前的文件：{list}"),
    (" · {n} base look(s) re-estimated (saved by an earlier version)", " · {n} 张的相机默认色调已重估（旧版本保存）"),
    ("Batch-rendering {done}/{total} …", "批量渲染 {done}/{total} …"),
    ("Pasting recipe to {n} photos…", "粘贴配方到 {n} 张…"),
    ("Adjustments pasted to {ok} photo(s)", "调整已粘贴到 {ok} 张照片"),
    ("{ok} succeeded, {fail} failed: {detail}", "{ok} 成功、{fail} 失败：{detail}"),
    ("batch paste", "批量粘贴"),
    ("Preview resolution {px}px — re-decoded", "预览分辨率 {px}px — 已重解码"),

    // ── Status bar · Ctrl+S (export.rs save_xmp) ─────────────────────────────
    // No save line names a path, a file format or Lightroom (2026-11-18).
    ("develop saved", "显影已保存"),
    ("develop saved · the retouched image stays linked — reopening brings it back",
        "显影已保存 · 修过的图仍然关联着——重新打开会带回来"),
    ("nothing to save — this photo has no adjustments", "这张照片没有调整，不用保存"),
    ("saved adjustments cleared — this photo is back to untouched",
        "已清掉存过的调整——这张照片回到没编辑的样子"),
    ("saved adjustments cleared, but that could not be recorded ({err}) — AutoShade may ask again about an .xmp beside this photo",
        "已清掉存过的调整，但这件事没能记下（{err}）——之后可能会再问到照片旁的 .xmp"),
    // M6a export-side lossy-projection disclosure (util::xmp_loss_line): the
    // counts come from the writer's own per-mask verdicts, so these are pure
    // labels — an empty list prints nothing at all. Said only by 「Export .xmp
    // beside the photo」, never on Save or an Analyze landing (owner's ruling
    // 2026-11-17).
    ("the Lightroom XMP does not carry: {list} (recipe.json keeps all of it)",
        "Lightroom XMP 不会带走：{list}（recipe.json 全部保留）"),
    ("bitmap masks ×{n}", "位图蒙版 ×{n}"),
    ("muted masks ×{n}", "已静音蒙版 ×{n}"),
    (" Spatial tile {id} uses {carrier}: maximum refinement alpha change {delta}, rendered change {rendered}, hard-cell residual raster/native {fidelity}.", " 空间块 {id} 使用 {carrier}：细化的最大权重变化 {delta}，渲染变化 {rendered}，原始单元残差 位图/原生 {fidelity}。"),
    (" Zoned {label} accepted {k} bands after {trials} trials: residual R2={r2}, breaks={breaks}, overlap={overlap}, deltaE {before} -> {after}, seam {seam_before} -> {seam_after}, target steps {step_before} -> {step_after}, worst cell regression {regression}.", " 区域 {label} 在 {trials} 次试算后接受 {k} 段：残差 R2={r2}，分界={breaks}，重叠={overlap}，色差 {before} → {after}，边界 {seam_before} → {seam_after}，目标边界 {step_before} → {step_after}，最差单元回退 {regression}。"),
    (" Zoned {label} kept the current recipe: the residual did not earn bands (R2={r2}).", " 区域 {label} 保留现有配方：残差未支持分段（R2={r2}）。"),
    (" The zones were fitted again with the global controls held at their starting values, and that recipe ships: the frame reads {alone} against {solved} with the global solve. Where a zone's own correction explains what a frame-wide control was moved for, the smaller domain keeps it.", " 把全局控件固定在起始值后重新拟合了各分区，采用的是这份配方：整幅读数 {alone}，带全局求解时为 {solved}。全幅控件为之而动的东西，若某个分区自己的校正就能说明，就交给范围更小的那一个。"),
    (" Zoned {label} keeps the correction of the zone it divides: its own solve read {with} on its own pixels against {without} under that correction, short of a gain of FIT_QUANT {quant}.", " 区域 {label} 沿用它所细分的那个分区的校正：它自己的求解在自己的像素上读数 {with}，沿用该校正时为 {without}，增益不足 FIT_QUANT {quant}。"),
    (" The shared shrink was then released on each axis in turn: the tone dials stand at {tone} of the solved move and the colour dials at {colour} — the gate reads the luma rim and the colour rim separately, and a seam on one axis is not evidence against the other.", " 随后逐轴放开共享收缩：影调类控件保留求解值的 {tone}，颜色类控件保留 {colour}——边界门分别读亮度边缘与颜色边缘，一条轴上的接缝不构成另一条轴的证据。"),
    (" Zoned {label} kept the current recipe: {k} trial bands regressed or failed a gate ({reason}, {trials} trials); R2={r2}, breaks={breaks}, overlap={overlap}, deltaE {before} -> {after}, seam {seam_before} -> {seam_after}, target steps {step_before} -> {step_after}, worst cell regression {regression}.", " 区域 {label} 保留现有配方：{k} 段试算回退或未通过门控（{reason}，{trials} 次试算）；R2={r2}，分界={breaks}，重叠={overlap}，色差 {before} → {after}，边界 {seam_before} → {seam_after}，目标边界 {step_before} → {step_after}，最差单元回退 {regression}。"),
    ("bitmap components omitted ×{n}", "位图组件未写入 ×{n}"),
    ("mask rasters not embedded ×{n}", "蒙版栅格未嵌入边车 ×{n}"),
    (" Zoned {label} colour controls shipped at {share} of the solved move on REGION evidence: the pixel-scale reading withholds hue bands [{hue_bands}], the full move was refused by the target's own 12x8 cell means ({full}), and at this share {converged} of the region moved closer, {diverged} moved away, and {aligned} moved in the direction its own target asks for.",
        " 分区 {label} 的色彩控件按区域证据、以求解移动的 {share} 份额发布：像素尺度的读数暂不调整色相 [{hue_bands}]，完整移动被目标自身的 12x8 单元均值拒绝（{full}），按此份额区域的 {converged} 更接近目标，{diverged} 反而远离，{aligned} 的移动方向与各自目标要求的方向一致。"),
    (" Zoned {label} tone controls shipped at {share} of the solved move on REGION evidence: the pixel-scale reading withholds luma ranges [{luma_ranges}], the full move was refused by the target's own 12x8 cell means ({full}), and at this share {converged} of the region moved closer, {diverged} moved away, and {aligned} moved in the direction its own target asks for.",
        " 分区 {label} 的影调控件按区域证据、以求解移动的 {share} 份额发布：像素尺度的读数暂不调整亮度范围 [{luma_ranges}]，完整移动被目标自身的 12x8 单元均值拒绝（{full}），按此份额区域的 {converged} 更接近目标，{diverged} 反而远离，{aligned} 的移动方向与各自目标要求的方向一致。"),
    // R27 Batch-4 (L-08). The odd member of the export bucket: the brush group
    // IS written to the sidecar, complete — so the phrase has to break out of
    // the frame sentence's 「不会带走」 rather than sit inside it. Since R29
    // Batch-6b what it breaks out to say is the AI line's correction, one
    // notch weaker: the brush IS drawn here, from a measurement of Lightroom's
    // own kernel rather than from Adobe's code, so the alpha is ours.
    ("brush masks ×{n} drawn from our measured model, not Adobe's raster",
        "画笔蒙版 ×{n} 由本机实测模型渲染——非 Adobe 原栅格"),
    // The AI mask's line has to carry the OPPOSITE correction to the brush's:
    // the sidecar gets the intent WHOLE (Lightroom will rebuild its own mask
    // from it), so nothing was left out of the XMP — what differs is the alpha
    // this app drew. 「非 Adobe 原栅格」 is the load-bearing half.
    ("AI masks ×{n} re-derived locally — not Adobe's raster",
        "AI 蒙版 ×{n} 由本机重算——非 Adobe 原栅格"),
    // No 「未带走」 on these two: the frame sentence above is already
    // 「…不会带走：」, and "will not carry: radial rotation NOT CARRIED" reads as
    // the opposite of what happened (R22 L5). The English labels are bare nouns
    // for exactly that reason.
    ("radial rotation ×{n}", "径向旋转 ×{n}"),
    // R25 P5: when the writer CAN name the angle it dropped, it does — and it
    // says why, because 「radial rotation ×1」 leaves a photographer unable to
    // tell a deliberate limit from a bug. The bare label above stays as the
    // fallback for a rotation with no nameable angle (`util::rotation_degrees`).
    // v0.32.0 changed the REASON, not the line: `crs:Angle`'s sign and pivot are
    // measured now and the projection carries the tilt, so what is left is a
    // document that declares no frame — the pixel→normalised fold has no aspect
    // to fold with (`xmp::FrameAspect`).
    ("Rotation {a}° not written to XMP (frame size unknown)",
        "旋转 {a}° 未写入 XMP（画幅尺寸未知）"),
    ("recolour past Temp/Tint's reach ×{n}", "重上色超出色温/色调范围 ×{n}"),
    // R24-5 M0: the same line NAMES the masks now (「which of my twelve?」 was
    // the half a count could not answer), and grew a GLOBAL bucket beside the
    // mask one — an active control the engine renders that the sidecar has no
    // property for. The two labels below are the only members of that bucket
    // today; the tier registry decides membership, not this list.
    ("+{n} more", "另 {n} 个"),
    ("(unnamed)", "（无名）"),
    // A mask of the manual layer, named in the loss line: each layer numbers its own.
    ("manual layer: {name}", "手动层：{name}"),
    ("Colour field", "颜色场"),
    ("engine-only", "仅本机引擎"),
    ("Show/mute the colour field without losing its amount",
        "显示或静音颜色场，而不丢失它的强度"),
    ("Remove the colour field", "移除颜色场"),
    ("A smooth local colour/tone field the reverse fit solved. It renders here and in every export from this app; classic XMP has no way to carry it, so Lightroom sees the rest of this recipe without it.",
        "反推解出的一片平滑局部色彩/影调场。它在这里以及本应用的每次导出中渲染；经典 XMP 无法承载它，因此 Lightroom 只会收到这份配方的其余部分，不含它。"),
    ("camera base curve", "相机基础曲线"),
    ("colour field", "颜色场"),
    ("fill layers", "填充图层"),
    ("the manual layer (the adjustments made over the finished picture)", "手动层（在成片上做的调整）"),
    ("lens profile correction", "镜头配置文件校正"),
    ("lens vignetting (this engine's; Lightroom applies its own profile's)", "镜头暗角（本引擎的；Lightroom 用它自己配置文件的暗角）"),
    ("profile vignetting amount (no Adobe lens profile here to name)", "配置文件暗角强度（本机没有可指名的 Adobe 镜头配置文件）"),
    ("profile distortion amount (no Adobe lens profile here to name)", "配置文件畸变强度（本机没有可指名的 Adobe 镜头配置文件）"),
    // The import direction of the same fact (workers.rs, the Opened handler).
    ("this .xmp carries {n} setting(s) AutoShade does not render: {list}",
        "这个 .xmp 里有 {n} 项 AutoShade 不渲染的设置：{list}"),
    ("could not clear the saved edits: {err}", "无法清除已保存的编辑：{err}"),
    ("save postponed: this photo is being changed by another AutoShade process ({err}); your canvas remains unsaved — retry",
        "保存已推迟：另一个 AutoShade 进程正在修改这张照片（{err}）；画布上的编辑尚未保存 — 请稍后重试"),
    ("{n} clear(s) could not be recorded: {detail} — AutoShade may ask again about an .xmp beside those photos",
        "有 {n} 次清除没能记下：{detail}——之后可能会再问到这些照片旁的 .xmp"),
    ("saved with warnings — the window stays open so they can be read; quit again to close: {detail}",
        "已保存，但有警告 — 窗口保持打开以便阅读；再次退出即可关闭：{detail}"),
    ("cancelled — the app is free again and the late result is discarded; no further AI call starts (one already on its way may still finish)",
        "已取消 — 应用已解锁，迟到结果将被丢弃；之后不会再发出 AI 调用（已经发出的那一次可能还会跑完）"),
    ("✕ Cancel", "✕ 取消"),
    ("the cancelled AI analysis is still finishing the request it had already sent — this re-arms when that ends",
        "已取消的 AI 分析还在等它已经发出的那一次请求结束 — 结束后此按钮会重新可用"),
    ("Stop: the app unblocks now and the late result is discarded. No further AI call starts — a request already on its way may still finish; local work runs out in the background",
        "停止：应用立即解锁，迟到结果将被丢弃。之后不会再发出 AI 调用，已经发出的那一次可能还会跑完；本机计算会在后台跑完"),
    ("over 999 retouch masters for this photo — clean up the masters folder first",
        "本照片的修饰母版已超过 999 个 — 请先清理母版文件夹"),
    (" · previous save backed up as v{n}", " · 之前的保存已备份为 v{n}"),
    ("● unsaved", "● 未保存"),
    ("This card differs from its saved develop — Ctrl+S saves every card; switching photos keeps unsaved work for this session only",
        "当前变体与已保存的显影不同——Ctrl+S 会保存所有变体；切换照片只会在本次会话中保留未保存的工作"),
    ("ready — restored this session's unsaved edits (● not saved yet; Ctrl+S)",
        "就绪 — 已恢复本会话未保存的编辑（● 尚未保存；Ctrl+S）"),
    ("recipe limits discarded {n} mask(s), {m} component(s), {c} curve point(s) and {s} string byte(s) on restore — the saved file exceeds the app's caps",
        "恢复时因配方上限丢弃了 {n} 个蒙版、{m} 个组合项、{c} 个曲线点、{s} 个字符字节 — 存档文件超出应用上限"),
    ("recipe limits discarded {n} mask(s), {m} component(s), {c} curve point(s) and {s} string byte(s) from the saved variant cards — the saved file exceeds the app's caps",
        "因配方上限从已存的变体丢弃了 {n} 个蒙版、{m} 个组合项、{c} 个曲线点、{s} 个字符字节 — 存档文件超出应用上限"),
    ("{n} extra develop layer(s) in the saved file were dropped — a develop holds one base layer and one manual layer",
        "存档文件里多出的 {n} 个显影层已丢弃——一份显影只有一个底层和一个手动层"),
    ("not saved — a develop-store write failed: {err}",
        "未保存 — 显影库写入失败：{err}"),
    ("this photo's variant list (variants.json in its develop store) cannot be read — background variants stay hidden and saving refuses until that file is repaired or deleted (the store's location is in Settings)",
        "此照片的变体清单（显影库里的 variants.json）无法读取 — 后台变体保持隐藏，保存将被拒绝，直到该文件修复或删除（显影库位置见设置）"),
    ("the saved develop is unreadable ({err}) — edits NOT fully restored; Ctrl+S would overwrite it (the unread save is backed up as a version first)",
        "已保存的显影无法读取（{err}）— 编辑未完整恢复；Ctrl+S 会覆盖它（未能读取的保存会先备份为版本）"),
    ("a saved develop exists but holds no effective edits", "已保存的显影存在但不含有效编辑"),
    ("the current variant holds no edits; this photo's saved edits live in {n} background variant(s)",
        "当前变体未作修改；本照片已保存的编辑在 {n} 个后台变体中"),
    ("No AI edit: the image model could not be used, so only a simple automatic exposure fix was applied (the AI panel says why). Not saved yet (Ctrl+S saves, Ctrl+Z undoes)",
        "没有 AI 调整：图像模型无法使用，只做了一个基本的自动曝光修正（原因见 AI 面板）。尚未保存（Ctrl+S 保存，Ctrl+Z 撤销）"),
    ("AI edit applied — the AI's self-check said: {v}. Not saved yet (Ctrl+S saves, Ctrl+Z undoes)",
        "AI 调整已应用 —— AI 自查结果：{v}。尚未保存（Ctrl+S 保存，Ctrl+Z 撤销）"),
    // Verdict decision words (advisor::decision_key) + the verdict line
    // skeleton, rendered at draw time so a language switch re-renders them.
    ("Accept", "接受"),
    ("Revise", "修订"),
    ("Reject", "驳回"),
    ("{decision} — {reasons}", "{decision} — {reasons}"),
    ("AI develop applied · saved", "AI 显影已应用 · 已保存"),
    ("AI develop applied · saved (previous save backed up as v{n})",
        "AI 显影已应用 · 已保存（之前的保存已备份为 v{n}）"),
    ("AI develop applied — but saving it failed: {err}",
        "AI 显影已应用——但保存失败：{err}"),
    ("AI develop applied — but NOT saved: backing up your existing save failed ({err}); Ctrl+S overwrites explicitly",
        "AI 显影已应用 — 但未保存：备份你已有的保存失败（{err}）；Ctrl+S 可显式覆盖"),
    (" · NOT persisted: backing up your existing save failed ({err}) — Ctrl+S to save explicitly",
        " · 未持久化：备份你已有的保存失败（{err}）— Ctrl+S 可显式保存"),
    ("AI develop applied — but NOT saved: this photo is being changed by another AutoShade process ({err}); Ctrl+S retries",
        "AI 显影已应用 — 但未保存：另一个 AutoShade 进程正在修改这张照片（{err}）；Ctrl+S 可重试"),
    (" · NOT persisted: the develop store could not be locked ({err}) — Ctrl+S to save explicitly",
        " · 未持久化：显影库无法加锁（{err}）— Ctrl+S 可显式保存"),
    ("Open a photo, or open a folder to browse your library.",
        "打开一张照片，或打开文件夹浏览图库。"),
    ("busy — variants unlock when the current task finishes",
        "忙碌中 — 当前任务完成后变体才可切换/删除"),
    ("busy — the photo opens when the current task finishes",
        "忙碌中 — 当前任务完成后照片才会打开"),
    (" · {n} develop warning(s): {detail}",
        " · {n} 条显影警告：{detail}"),
    ("busy — undo and redo unlock when the current task finishes",
        "忙碌中 — 当前任务完成后才可撤销/重做"),
    ("opened the first photo — {n} more ignored (drop their folder to browse them all)",
        "已打开第一张 — 其余 {n} 张被忽略（把它们所在的文件夹拖进来可整体浏览）"),
    ("The colour field was not pasted — its cells are measured on the source photo's own frame",
        "颜色场未粘贴 — 它的单元是在源照片自身画幅上量出来的"),
    ("{n} raster mask(s) not pasted — their rasters belong to the source photo (re-run AI select, or the reverse-fit, on each target)",
        "{n} 个栅格蒙版未粘贴 — 栅格属于源照片（请在各目标上重跑 AI 选择或反推）"),
    ("AI segmenting {what}… (first run auto-downloads the model; failures are reported here)",
        "AI 分割{what}中…（首次运行自动下载模型；失败会在此报告）"),
    ("Reset to its default", "重置为默认值"),
    // The Settings window's pages (2026-11-17): the navigation, the group
    // and row labels the pages added, and the footer's two hints that
    // replaced the intro paragraph.
    ("General", "通用"),
    ("Folders", "文件夹"),
    ("AI models", "AI 模型"),
    ("Advanced", "高级"),
    ("About", "关于"),
    ("Appearance", "外观"),
    ("Folder", "文件夹"),
    ("This photo", "这张照片"),
    ("All photos", "全部照片"),
    ("Path", "路径"),
    ("Version", "版本"),
    ("Changes on this page apply at once", "本页的更改立即生效"),
    ("Changes on this page take effect after 「Save settings」", "本页的更改在点「保存设置」后生效"),
    ("Saves to autoshade.local.json in your per-user AutoShade folder (never in a repo)",
        "保存到你 AutoShade 个人目录下的 autoshade.local.json（不在仓库里）"),

    // ── Status bar · WB / range pick + manual mask placement ─────────────────
    ("WB eyedropper: {k} K · tint {tint} — fine-tune in the Tone section",
        "WB 吸管：{k} K · tint {tint} — 可在色调区微调"),
    ("Color range: sampled — the 「Tolerance」 slider adjusts the selection width",
        "颜色范围：已取样 — 「容差」滑杆调节选中宽度"),
    ("Point Color: swatch {n} added — its sliders are in the Color Mixer section",
        "点颜色：已添加色样 {n}——它的滑块在颜色混合器中"),
    ("Point Color: that spot is almost grey, so no swatch could move it — pick a more colourful spot",
        "点颜色：该处几乎是灰色，色样无法移动它——请选颜色更饱和的一处"),
    ("Point Color: at most {n} swatches", "点颜色：最多 {n} 个色样"),
    ("Manual {n}", "手动 {n}"),
    // ZH must quote the panel's ACTUAL header 「局部蒙版」 (i18n "Local Masks
    // ({n})"), not a panel that doesn't exist.
    ("mask placed — pull its sliders in 「Local Masks」 at left (all 0 now, no visible effect yet)",
        "蒙版已放置 — 在左侧「局部蒙版」里拉滑杆（当前全为 0，无可见效果）"),

    // ── Status bar · generative fill / heal / clone ──────────────────────────
    ("write what to change (e.g. remove the wires on the left), or paint the area to remove (🖌 Paint area, in this section)",
        "写下要改什么（例如：去掉左侧的电线），或在本节点「🖌 涂抹区域」涂抹要移除的区域"),
    ("generative fill (full-res render)… (slow, minutes)", "生成填充（全分辨率渲染）…（慢，数分钟）"),
    ("generative fill via gpt-image… (high quality can run minutes — progress in the status bar; ✕ Cancel to stop)",
        "gpt-image 生成填充中…（高质量可能需要数分钟——进度见状态栏；✕ 取消可停止）"),
    ("changed {pct}% of the picture → {path} (a fill layer over the base layer — Ctrl+Z takes it off; the card's own pixels are untouched)",
        "已改动画面的 {pct}% → {path}（作为填充图层盖在底层之上——Ctrl+Z 可撤下；变体自己的像素不动）"),
    ("filled → {path} (a fill layer over the base layer — Ctrl+Z takes it off; the card's own pixels are untouched)",
        "已填充 → {path}（作为填充图层盖在底层之上——Ctrl+Z 可撤下；变体自己的像素不动）"),
    (" · the look is in the base layer; the manual layer over it is empty",
        " · 样子在底层，上面的手动层是空的"),
    (" · your earlier adjustments are in the base layer too, and the sliders over it start at 0",
        " · 之前的调整也在底层，它上面的滑杆从 0 开始"),
    ("paint the spots first (🖌 Paint area, in this section), then Heal area",
        "先在本节点「🖌 涂抹区域」涂抹瑕疵，再「修复涂抹区域」"),
    ("healing painted area…", "修复涂抹区域中…"),
    ("AI healing… (~10-30s)", "AI 去瑕疵中…（约 10-30 秒）"),
    ("healed {n} spot(s) → {path}", "已修复 {n} 处 → {path}"),
    ("Clone source sampled — brush the area to cover, then 「⎘ Clone painted area」",
        "克隆源已取样 — 画笔涂要覆盖的区域，然后「⎘ 克隆已涂区域」"),
    ("Alt+click to set the clone source first", "先 Alt+点击取克隆源点"),
    ("Brush the area to clone over first", "先用画笔涂要克隆覆盖的区域"),
    ("Cloning… (local pixel compute)", "克隆中…（本地像素运算）"),
    ("Cloned {n} spot(s) → {path}", "克隆 {n} 处 → {path}"),

    // ── Active AI denoise (on-canvas, Detail section) ────────────────────────
    // 「now」 vs the Export section's 「on export」 (R22 #16): two TIMINGS of one
    // SCUNet denoiser, which the shared 🤖 prefix alone could not tell apart.
    // ZH keeps this block's 去噪 and the export block's 降噪 — see the note at
    // the export-settings entries.
    ("🤖 AI Denoise now", "🤖 立即 AI 去噪"),
    // The verb's OWN dial (2026-09-13; user decision 2026-09-12 — a control
    // sits in the fold whose verb reads it). The Export fold's twin below
    // keeps that block's 降噪.
    ("AI denoise strength", "AI 去噪强度"),
    ("Detail AI denoise strength, independent of the Export section. On a RAW, the dial removes luminance grain after demosaic in linear light; the default targets Lightroom Denoise 50. Higher is cleaner, 100% is the complete network output. Every positive strength keeps clean colour; exactly 0% leaves the input untouched. Already-rendered images (JPEG, PNG, TIFF, a retouched or AI result) use a different denoiser with its own 50% default. Double-click to reset this source type.", "细节一节的 AI 降噪强度，与导出一节独立。RAW 上这把滑杆在去马赛克后以线性光去除亮度颗粒，默认值以 Lightroom 降噪 50 为参照。调高更干净，100% 是网络的完整输出。任何正强度均保留干净的颜色，恰好 0% 则保持原片不变。已成像的图（JPEG、PNG、TIFF，或修饰/AI 结果）用另一个去噪模型，独立默认值为 50%。双击重置当前源类型的强度。"),
    ("Denoise this card's pixels at full resolution — a RAW on its sensor mosaic before demosaic, an already-rendered image through its own denoiser — and land the result as a new ◈ Denoised negative card carrying this card's develop; the card you started from keeps its pixels (first run downloads the model)",
        "对这个变体的像素做全分辨率去噪——RAW 在 RAW 原始数据上、已成像的图走它自己的去噪模型——结果落成新的「◈ 去噪底片」变体，带着这个变体的显影；你出发的那个变体像素不动（首次运行会下载模型）"),
    // The ◈ card's own line in the strip (2026-09-15).
    ("◈ Denoised negative", "◈ 去噪底片"),
    ("The negative AI-denoised into its own master: develop it like the ▣ card, reverse-fit and reimagine read it as the negative while it exists; a .xmp from it carries the sliders only — run Lightroom's own Denoise there",
        "AI 去噪后的底片，自成母图：像 ▣ 原片变体一样显影；它存在时反推与生图都以它为底片；从它写出的 .xmp 只带滑杆——去噪在 Lightroom 里用它自己的去噪"),
    // The capability arm. WORD-FOR-WORD the segmentation buttons' missing-
    // sidecar line (only the env var and the file name differ), because it is
    // word-for-word the same situation — a release package ships neither
    // helper — and two wordings for one condition is how a user concludes they
    // are two different problems.
    ("This feature needs AutoShade's Python helpers, which this download does not include. Install the full package, or (advanced) set AUTOSHADE_DENOISE_SCRIPT and AUTOSHADE_DENOISE_RAW_SCRIPT to the paths of denoise.py and denoise_raw.py",
        "此功能需要 AutoShade 的 Python 配套脚本，当前安装包未包含。请安装完整版，或（高级）把 AUTOSHADE_DENOISE_SCRIPT 与 AUTOSHADE_DENOISE_RAW_SCRIPT 设为 denoise.py 与 denoise_raw.py 的路径"),
    ("AI denoise (full frame)… (GPU sidecar, can take minutes; first run downloads the model)",
        "AI 去噪（全画幅）中…（GPU 边车，可能需数分钟；首次运行会下载模型）"),
    // v1.5.0 Track S — 堆栈/合成
    ("Stack", "堆栈"),
    ("▦ Stacked", "▦ 堆栈"),
    ("HDR merge", "HDR 合并"),
    ("Exposure fusion", "曝光融合"),
    ("Focus stack", "景深合成"),
    ("Noise stack", "降噪堆栈"),
    ("Merge several frames of one scene into a new ▦ negative. This card's frame is the reference — its framing and its exposure are the ones the result keeps — and the frames you pick join it.",
        "把同一场景的多帧合并成一张新的 ▦ 底片。当前这个变体的画面是基准——成片保留它的取景和它的曝光——你挑的帧并进来。"),
    ("HDR merge: an exposure bracket into one frame holding the whole range, with the recovered stops handed to the SDR rendition section. Exposure fusion: the same bracket blended where each frame looks best, with no HDR in between — a finished picture rather than data. Focus stack: a focus sweep into one frame sharp throughout. Noise stack: repeated frames of a still scene averaged, so the signal adds and the noise does not, and anything that moved through one frame is dropped.",
        "HDR 合并：把一组包围曝光并成一张容得下整个动态范围的画面，恢复出的档位交给「HDR 与 SDR」那一节。曝光融合：同一组包围曝光，按每帧最好看的地方混合，中间不生成 HDR——给的是成片，不是数据。景深合成：把一次对焦包围并成一张通篇清晰的画面。降噪堆栈：同一静止场景的重复帧取平均，信号叠加而噪声不叠加，某一帧里走过去的东西会被丢掉。"),
    ("Shot on a tripod (skip alignment)", "用三脚架拍的（跳过对齐）"),
    ("Alignment is the expensive half of a stack, and on frames that really are registered there is nothing for it to find — measured on a five-frame noise stack, the grain fell 2.03x with it skipped and 1.97x with it running. Leave it off for handheld frames.",
        "对齐是堆栈里最费时间的一半；而对本来就已经配准好的帧，它找不到可对的东西——五帧降噪堆栈实测：跳过对齐时噪声降到 1/2.03，跑对齐时降到 1/1.97。手持拍的不要勾。"),
    ("▦ Stack with other frames…", "▦ 与其他帧堆栈…"),
    ("Pick the other frames of this scene. They must be the same size as this one; the merge runs at full resolution and lands as a new ▦ card carrying this card's develop, and the frame you started from keeps its pixels.",
        "挑出这个场景的其他帧。它们必须和当前这张同尺寸；合并按全分辨率跑，落成一个新的 ▦ 变体并带上当前变体的显影，你出发的那一帧保留自己的像素。"),
    ("Several frames of this scene merged into their own master: develop it like the ▣ card, reverse-fit and reimagine read it as the negative while it exists; a .xmp from it carries the sliders only — the merged pixels live in the master beside it",
        "这个场景的多帧合并成的独立母图：像 ▣ 原片变体一样显影它，它在的时候反推和生图都把它当底片读；从它导出的 .xmp 只带滑杆——合并后的像素在旁边那张母图里"),
    ("Stacking {n} frames… (local pixel compute, minutes at full resolution)",
        "正在堆栈 {n} 帧…（本地像素计算，全分辨率下要几分钟）"),
    ("stacked {n} frames ({how}) → {path} (new ▦ card; the frame you started from is untouched)",
        "已堆栈 {n} 帧（{how}）→ {path}（新的 ▦ 变体；你出发的那一帧未动）"),
    (" · aligned by up to {px} px", " · 最多对齐了 {px} px"),
    (" · {pct}% of the frame was outside at least one source", " · 画面有 {pct}% 落在至少一帧之外"),
    (" · recovered {ev} EV above the first frame's white — the SDR rendition sliders now mean something",
        " · 在首帧的白点之上恢复了 {ev} EV——SDR 呈现的那几个滑杆现在有意义了"),
    ("AI denoised on the sensor mosaic → {path} (new ◈ card; the card you started from is untouched)",
        "已在 RAW 原始数据上完成 AI 去噪 → {path}（新的 ◈ 变体；你出发的那个变体未动）"),
    ("AI denoised (a baked source, so SCUNet on developed pixels) → {path} (new ◈ card; the card you started from is untouched)",
        "AI 去噪完成（烘焙图，走 SCUNet）→ {path}（新的 ◈ 变体；你出发的那个变体未动）"),
    ("rendering full-resolution → {path} … (this ◈ card is already denoised — the export-time AI denoise sits out)",
        "正在渲染全分辨率 → {path} …（这个 ◈ 变体已经去噪——导出时 AI 降噪不再运行）"),
    ("An operation is still running — wait for it to finish, then close",
        "还有操作在运行——等它完成后再关闭"),
    ("over 999 generated variants for this photo — clean up the masters folder first",
        "这张照片的生成变体已超过 999 个——请先清理母版文件夹"),

    // ── Status bar · reimagine / reverse-fit / style prompt ──────────────────
    ("AI generating… (gpt-image; high quality can run minutes — progress in the status bar; ✕ Cancel to stop; hi-res input needs a full-frame develop first)",
        "AI 生成出片中…（gpt-image；高质量可能需要数分钟——进度见状态栏；✕ 取消可停止；高分辨率输入需先全幅显影）"),
    ("「AI generated」variant created → {path} · edits on it continue on an ✎ card, or 「Reverse-fit」",
        "已生成「AI 生成」变体 → {path} · 在它上面的编辑会转到「✎」变体继续，或「反推配方」"),
    ("Reverse-fitting… (global + semantic/ranges + spatial tiles)",
        "反推配方中…（全局 + 语义/亮度范围 + 空间图块）"),
    ("Reverse-fitting… (statistical fit, local compute)", "反推配方中…（统计拟合，本地运算）"),
    ("Reverse-fit done: difference from target {before}→{after} (lower = closer) · created a「Reverse-fit」variant (editable / XMP / full-res)",
        "反推完成：与目标的差异 {before}→{after}（越小越接近）· 已建「反推」变体（可编辑/导 XMP/出全分辨率）"),
    (" · includes sky-zone correction (editable in the base layer's mask panel; native masks export to XMP and remaining losses are named)",
        " · 含天空分区校正（在底层的蒙版面板可调；原生蒙版写入 XMP，其余损失分别说明）"),
    (" · includes native range correction (adjustable in the base layer's mask panel and written to XMP)",
        " · 含原生范围校正（在底层的蒙版面板可调，并会写入 XMP）"),
    (" · then AI review (vision call)", " · 拟合后 AI 打分（vision 调用）"),
    (" · AI review: match {score}/100 — {critique}",
        " · AI 打分：匹配 {score}/100——{critique}"),
    (" · AI review unavailable ({err}) — the fit itself already landed",
        " · AI 打分不可用（{err}）——反推本身已完成"),
    // ── R33: the solver facts the status line opens with
    (" · full solve (all develop controls)", " · 完整求解（全部显影控制）"),
    (" · mood-only match (the two images differ in content, so only overall tone and colour were matched)",
        " · 仅匹配氛围（两张图内容不同，只匹配整体影调与色彩）"),
    (" · matched pixel to pixel (difference {fine} at pixel scale, {coarse} at layout scale)",
        " · 逐像素配对（差异：像素尺度 {fine}，布局尺度 {coarse}）"),
    (" · matched by cell statistics only (difference {fine} at pixel scale, {coarse} at layout scale)",
        " · 仅按单元统计配对（差异：像素尺度 {fine}，布局尺度 {coarse}）"),
    // ── R23-6: the reverse-fit's own status facts (workers::render_fit_note)
    (" · ⚠ THE REVERSE-FIT WAS DISCARDED: every version of it rendered farther from the target than your untouched photo, so the recipe was reset to neutral — this is the same as not having reverse-fitted at all",
        " · ⚠ 反推结果已被丢弃：它的每一个版本渲染出来都比你未处理的原图离目标更远，配方已重置为中性——这与没有做反推是一样的"),
    (" · ⚠ the reference's proportions do not match this photo — it was cropped, or it is not the same frame; either way the two distributions are not comparable",
        " · ⚠ 参考图与本图的比例不一致——它被裁切过，或者不是同一张；两者都会让两边的分布无法相比"),
    (" · retry: AI review BEFORE saving, up to one guided retry",
        " · 重试：保存之前先做 AI 复查，最多一次按提示的重试"),
    (" · retry: the review found nothing this app can act on — the plain fit stands",
        " · 重试：复查没有给出本应用做得了的动作——保留原始反推结果"),
    (" · retry: the review asked for {action}, which could not be carried out — the plain fit stands",
        " · 重试：复查要求「{action}」，但它没能生效——保留原始反推结果"),
    (" · retry: tried {action} on the review's suggestion and kept it (it re-scored at least as high)",
        " · 重试：按复查提示试了「{action}」，已采用（复查分数不低于原分）"),
    (" · retry: tried {action} on the review's suggestion and discarded it (it re-scored lower)",
        " · 重试：按复查提示试了「{action}」，已丢弃（复查分数更低）"),
    ("Reverse-fit failed", "反推失败"),
    ("Style prompt extracted → filled into the Generate image prompt (also saved <stem>.style.txt in the delivery folder)",
        "风格提示词已提取 → 已填入「AI 生成出片」提示词（同时把 <stem>.style.txt 存到成片文件夹）"),
    ("Extracting style prompt… (vision, ~5-20s)", "提取风格提示词中…（vision，约 5-20 秒）"),
    ("Style extraction failed", "风格提取失败"),

    // ── Shortcuts cheat-sheet window (title + both columns) ───────────────────
    ("⌨ Shortcuts", "⌨ 快捷键"),
    ("Open photo", "打开照片"),
    ("Undo / Redo", "撤销 / 重做"),
    ("Copy recipe / paste to selected", "复制配方 / 粘贴到选中"),
    ("Step through the library", "图库走图"),
    ("Step through the library (outside the controls panel)", "图库走图（指针不在控制面板上时）"),
    ("Zoom in / out / fit / 1:1", "放大 / 缩小 / 适配 / 1:1"),
    ("Enter / exit crop", "进入 / 退出裁剪"),
    ("Brush size (paint / clone armed)", "笔刷大小（画笔 / 克隆已启用时）"),
    ("Hide / show the side panels", "隐藏 / 显示侧栏"),
    ("Hover a slider + ↑/↓", "悬停滑杆 + ↑/↓"),
    ("Nudge its value (Shift ×10)", "微调数值（Shift ×10）"),
    ("B (hold)", "B（按住）"),
    ("Compare original", "对比原图"),
    ("Toggle mask overlay (crop: cycle grid)", "蒙版覆盖层开关（裁剪中：切换网格线）"),
    ("Commit the crop (exit the tool)", "提交裁剪（退出工具）"),
    ("WB eyedropper", "白平衡吸管"),
    ("Retouch stamp", "修饰图章"),
    ("Paint mask brush", "画笔蒙版"),
    ("Linear / radial gradient", "线性 / 径向渐变"),
    ("Shift (while drawing a gradient)", "Shift（画渐变时）"),
    ("Lock to horizontal / vertical", "锁定水平 / 垂直"),
    ("Before / after (toggle)", "原图 / 效果切换（锁定）"),
    ("Side-by-side ↔ single view", "并排 ↔ 单图视图"),
    ("Toggle clipping warning", "削波警告开关"),
    ("Exit tool / close this window", "退出当前工具 / 关闭本窗"),
    ("This cheat-sheet", "本速查表"),
    ("Scroll", "滚轮"),
    ("Zoom (toward cursor)", "缩放（指向光标）"),
    ("Double-click canvas", "双击画布"),
    ("Space+drag / middle-drag", "空格+拖 / 中键拖"),
    ("Pan", "平移"),
    ("Drag when zoomed", "放大后直接拖"),
    ("Pan (Ctrl+drag = box-select)", "平移（Ctrl+拖 = 框选）"),
    ("Alt+click", "Alt+点击"),
    ("Sample clone source", "克隆取源点"),
    ("Slider double-click / right-click", "滑杆双击 / 右键"),
    ("Curve: click / drag / drag-out", "曲线：点击/拖/拖出框"),
    ("Add / move / delete point", "加点 / 移点 / 删点"),
    ("Drag a mask handle", "蒙版手柄拖拽"),
    ("Reshape / move the selected mask", "改形 / 移动选中蒙版"),

    // ── Drag & drop overlay ──────────────────────────────────────────────────
    ("Drop to open", "松开打开"),

    // ── Round-2 polish batch (quit guard / develop store /
    //    versions delete / settings statuses) ─────────────────────────────────
    // ("AI verdict") retired in round 10: the section title has been the bare
    // "AI" key since the UX batch — the old key matched no call site.
    ("No photo open.", "未打开照片。"),
    ("Before (source)", "原图（源）"),
    ("Version v{n} deleted", "版本 v{n} 已删除"),
    ("Delete v{n} failed: {err}", "删除 v{n} 失败：{err}"),
    ("{n} photo(s) have edits that were never saved:", "{n} 张照片的编辑尚未保存："),
    ("Save all & quit", "全部保存并退出"),
    ("Discard & quit", "放弃并退出"),
    ("Cancel", "取消"),
    ("Develop store", "显影库"),
    // R25: the read-only segmentation-sidecar row (closing R22-1 as the
    // security ruling it is — see panels/settings.rs).
    ("Segmentation helper", "分割脚本"),
    ("Set with the AUTOSHADE_SEGMENT_SCRIPT environment variable (not editable here, because the app runs this file)",
        "用环境变量 AUTOSHADE_SEGMENT_SCRIPT 设置（此处不能改，因为程序会运行这个文件）"),
    ("Where saved develops live: recipes, saved versions and mask rasters — one folder per photo, keyed by its absolute path. Override the location with the AUTOSHADE_DATA_DIR environment variable.",
        "已保存显影的存放地：配方、存下的版本与蒙版栅格 — 每张照片一个文件夹，按其绝对路径键控。可用 AUTOSHADE_DATA_DIR 环境变量改存放位置。"),
    // R22-8 · SF8-C: the row shows the OPEN photo's hash subdirectory, so it
    // needs a way in — the folder name is a hash nobody can retype.
    ("🗂 Show in file manager", "🗂 在文件管理器中打开"),
    ("Open this folder in your file manager", "在文件管理器中打开这个文件夹"),
    ("Nothing saved for this photo yet — the folder appears with the first save",
        "这张照片还没有任何保存内容——第一次保存后文件夹才会出现"),
    ("could not open the folder: {err}", "无法打开文件夹：{err}"),
    ("Import develops from an old ./out folder…", "从旧 ./out 文件夹导入显影…"),
    ("Saves made before v0.13 lived in a ./out folder next to wherever the app was launched. If your old edits are missing, point this at that folder — its recipes / XMP / versions migrate into the develop store.",
        "v0.13 之前的保存放在启动目录旁的 ./out 里。如果旧编辑不见了，把这里指向那个文件夹 — 其中的配方/XMP/版本会迁入显影库。"),
    ("Open a folder first — import migrates the photos currently in the gallery",
        "请先打开文件夹 — 导入只迁移当前图库里的照片"),
    ("Importing develops from {path} …", "正在从 {path} 导入显影…"),
    ("Imported saved develops for {n} photo(s) from {path}",
        "已从 {path} 导入 {n} 张照片的已保存显影"),
    ("import failed", "导入失败"),
    ("fetching models…", "正在拉取模型列表…"),
    ("fetched {n} models ({chat} chat · {img} image)",
        "已拉取 {n} 个模型（{chat} 对话 · {img} 图像）"),
    ("fetch failed: {err}", "拉取失败：{err}"),
    ("model list discarded — settings changed while it was being fetched",
        "已丢弃模型列表 —— 拉取期间设置已变更"),
    ("{chat} chat", "{chat} 个对话模型"),
    ("List the models THIS endpoint serves (GET /models). The analysis role has its own endpoint and key, so it gets its own list.",
        "列出「这个」端点提供的模型（GET /models）。分析角色有自己的端点和密钥，因此有自己的列表。"),
    ("Reasoning effort", "推理等级"),
    ("API style", "接口风格"),
    ("Image-gen API", "生图接口"),
    ("OpenAI standard (/images/edits)", "OpenAI 标准（/images/edits）"),
    ("Custom", "自定义"),
    ("empty — saved as OpenAI standard", "留空 = 按 OpenAI 标准保存"),
    ("✓ template is valid", "✓ 模板有效"),
    (
        "Describe the provider's image-edit call as JSON, sent to the Base URL above with the API key above: \"path\" is added to the Base URL, \"body\" is what is sent, and \"reply\" is \"image\" when the answer is the picture itself, or a JSON pointer to its base64 (default /data/0/b64_json). An optional \"models\" is a path on the same Base URL that lists the models this call takes, and Fetch models then offers those. In the body, {model} {prompt} {image} {image_data_url} {mask} {mask_data_url} {marked} {marked_data_url} {marked_note} {reference} {reference_data_url} {reference_note} {width} {height} {size} {aspect_ratio} {quality} are filled in; {aspect_ratio} is the shape, such as 3:2, and {mask} is white where the picture should change. For a provider with no mask parameter, send {marked} (the picture with the painted area tinted red) as another image and put {marked_note} after {prompt}: it tells the model to change only the red area. All three are left out when nothing is painted. A Workshop step that names a bench photo as a reference sends it as {reference}, to put right after {image}, with {reference_note} saying what it is; without {reference} such a step is refused.",
        "用 JSON 写下改图请求，发往上面的基础 URL、带上面的 API 密钥：\"path\" 接在基础 URL 后面，\"body\" 是发送的内容，\"reply\" 填 \"image\" 表示回复本身就是图片，或填一个指向其 base64 的 JSON 指针（默认 /data/0/b64_json）。可以再加一项 \"models\"：同一个基础 URL 下列出这个调用可用模型的地址，「拉取可用模型」就只列出那些。body 里的 {model} {prompt} {image} {image_data_url} {mask} {mask_data_url} {marked} {marked_data_url} {marked_note} {reference} {reference_data_url} {reference_note} {width} {height} {size} {aspect_ratio} {quality} 会被填入实际值；{aspect_ratio} 是画面比例，如 3:2；{mask} 中白色是要改的区域。接口没有区域参数时，把 {marked}（涂抹区域染成红色的同一张图）作为另一张图发送，并在 {prompt} 后面接上 {marked_note}：它让模型只改红色区域。没有涂抹时这三项都不发。工坊里把台面上另一张照片当参照的那一步会把它作为 {reference} 发送，放在 {image} 后面，{reference_note} 说明它是什么；模板里没有 {reference} 时这一步会被拒绝。",
    ),
    ("⚠ takes no images, per /models", "⚠ 按 /models 所列，此模型不接受图像"),
    ("this model takes no tier, per /models — leave blank", "按 /models 所列，此模型没有推理等级，留空即可"),
    ("tiers per /models", "等级来自 /models"),
    ("Auto (Responses, then Chat)", "自动（先 Responses，再 Chat）"),
    ("Responses API", "Responses 接口"),
    ("Chat Completions", "Chat Completions 接口"),
    (
        "Which request shape the analysis role's calls with pictures send. Auto tries the Responses API first and, when the endpoint answers 404 or 405 there, sends the same call as a Chat Completion and remembers that until the app closes. Choose Chat Completions for an endpoint that serves only /chat/completions (most OpenAI-compatible endpoints); Responses API pins the original shape.",
        "分析角色带图调用的请求格式。自动：先用 Responses API，端点返回 404 或 405 时，把同一请求改以 Chat Completion 发送，并记住到应用关闭为止。只有 /chat/completions 的端点（多数 OpenAI 兼容端点）选 Chat Completions；Responses API 则固定用原格式。",
    ),
    ("provider default", "由供应商决定"),
    ("or type a tier", "或直接输入等级"),
    ("How hard the model is asked to think. Higher tiers cost more and take longer; blank leaves the choice to the provider. An endpoint that does not know the tier is retried without it.",
        "要求模型思考的深度。等级越高越贵越慢；留空则交由供应商决定。端点若不认识该等级，会自动去掉它重试。"),
    ("saved, but the key was not accepted — it contains characters that cannot appear in an HTTP header (a stray space or newline from a copy/paste?). Re-copy it and save again.",
        "已保存，但密钥未被接受——其中含有 HTTP 头不允许的字符（复制粘贴时多带了空格或换行？）。请重新复制后再保存。"),

    // ── UX batch (toolbar slim-down · AI section · Export section · tools) ──
    ("AI", "AI"),
    ("AI Analyze", "AI 分析"),
    ("The AI finishes the photo as you ask: the reference library or the Direction above (the switch picks one) is the brief, and Strength says how far to go. The analysis model edits the develop CONTROLS - sliders, colour tools, curves and masks - starting from the photo's initial develop; this computer renders the result, measures each area against the look the model stated (and the references' numbers), and scales each group of edits until it gets there. The result is checked against your brief; while it falls short the edits are revised, up to {rounds} times, each time from the best result so far, and the best is kept. Written into the sliders and saved whatever the check says (its verdict is in the rationale) - undoable, and every value can be tweaked by hand. COST: at most {n} analysis-model calls with images; no reverse fit.",
        "AI 按你的要求完成这张照片：按上方开关二选一，参考图库或「方向」文本就是要求，强度决定做到多远。分析模型从照片原来的显影出发，直接修改显影的控件——滑杆、色彩工具、曲线和蒙版；本机渲染结果，按模型说明的每个区域的样子（以及参考照片的数值）测量，再把每组改动加大或减小到位。结果会按你的要求检查；做得不够时从目前最好的结果出发再修订，最多 {rounds} 次，保留最好的一个。写进滑杆并保存，检查的结果写在说明里——可撤销，每个数值都能再手动调。费用：最多 {n} 次带图的分析模型调用；不做反推。"),
    // R23-4 · feedback #13: the thinking-mode switch and its cost disclosure.
    ("Deep thinking", "深度思考"),
    ("For the slider-value analysis only (the fallback where the AI edit cannot run): make the AI show its work and let it iterate. The proposal must first name what it sees, decide EACH tool family (tone / white balance / presence / HSL / colour grading / curves / detail / framing / masks) with a reason, state the look it is going for, and end by critiquing its own answer — those three sentences land in the 「Deep thinking」 box under the rationale. It also asks the analysis model for one step more reasoning effort (only when a tier other than 「provider default」 is set in Settings), and lets the visual judge keep going until it scores well enough: 2 rounds at a balanced Strength, 3 above 70%. COST: that analysis is at worst 11 AI calls (6 with images, 9 high-detail frames); with this box ticked OR Strength above 70% — either one alone is enough — it is at worst 17 calls (10 with images, 17 high-detail), plus roughly 10-20% more output tokens per proposal. Batch and the eval harness never do this.",
        "只用于滑杆数值的分析（AI 调整无法运行时改用的分析）：让 AI 把思考过程写出来，并允许它反复改进。提案要先说明它读到的画面，对每一类工具（影调 / 白平衡 / 清晰与饱和 / HSL / 调色 / 曲线 / 细节 / 裁切 / 蒙版）逐一给出用或不用的理由，说明想要的成片效果，最后再对自己的结果做一次自查——这三段话会出现在说明下方的「深度思考」框里。它还会把分析模型的推理档位本次提高一级（仅在设置里选了「由供应商决定」以外的档位时有效），并让视觉复查继续跑到分数达标为止：强度中等时 2 轮，高于 70% 时 3 轮。费用：不开本项时一次分析最多 11 次 AI 调用（6 次带图，9 张高清图）；只要勾选本项，或把强度调到 70% 以上（两者占其一即可），最多 17 次调用（10 次带图，17 张高清图），每次提案还多约 10-20% 的输出 token。批处理与 eval 从不启用它。"),
    ("Direction", "方向"),
    ("Ctrl+Z · undo the last edit", "Ctrl+Z · 撤销上一步编辑"),
    ("Ctrl+Y · redo the undone edit", "Ctrl+Y · 重做撤销的编辑"),
    ("◫ Compare", "◫ 对比"),
    ("Export", "导出"),
    ("Export to the Destination (Destination + settings in the Export section)",
        "导出到「目标位置」（目标位置与设置都在「导出」一节）"),
    ("Format", "格式"),
    ("Save develop", "保存显影"),
    ("Ctrl+Shift+E (or Ctrl+E) · full-resolution render to the Destination below (follows the current variant's pixels); Destination + settings live in the Export section",
        "Ctrl+Shift+E（或 Ctrl+E）· 全分辨率渲染到下方「目标位置」（跟随当前变体的像素）；目标位置与其余设置都在「导出」一节"),
    ("Applied by 「Export」 in the toolbar (Ctrl+Shift+E, or Ctrl+E) and by 「Render」 in the library. The ▾ beside Export delivers one file to a path you pick without touching the Destination.",
        "由工具栏的「导出」（Ctrl+Shift+E，或 Ctrl+E）和图库的「渲染」使用。「导出」旁的 ▾ 只把这一次的文件写到你选的路径，不改「目标位置」。"),
    // R22-8 · SF8-A: hand the stored projection to Lightroom (which only ever
    // looks beside the photo). 边车 is this table's word for the RAW-adjacent
    // .xmp — see the terminology note in the XMP-save block.
    ("Export .xmp beside the photo", "导出 .xmp 到照片旁"),
    ("⚠ Overwrite the .xmp already there", "⚠ 覆盖已存在的 .xmp"),
    ("Write this variant's current adjustments as an .xmp into the photo's own folder, where Lightroom reads it. Changes you have not saved are included.",
        "把这个变体现在的调整写成 .xmp，放到照片所在的文件夹（Lightroom 从那里读）。还没保存的改动也算在内。"),
    ("This variant's look sits in an AI-generated image — an .xmp cannot carry it",
        "这个变体的效果在 AI 生成的图里——.xmp 带不走"),
    ("nothing to export — this variant has no adjustments", "这个变体没有调整，不用导出"),
    ("Import adjustments from an .xmp…", "从 .xmp 导入调整…"),
    ("Pick any .xmp file (Lightroom / Camera Raw settings). Its adjustments are read in as one step you can undo; Ctrl+S saves them.",
        "选一个 .xmp 文件（Lightroom / Camera Raw 存的设置）。里面的调整读进来算一步操作，可以撤销；按 Ctrl+S 保存。"),
    ("Open a photo first", "先打开一张照片"),
    ("could not read {file}: {err}", "读不了 {file}：{err}"),
    ("RAW only — a baked PNG/TIFF has no Lightroom sidecar convention, so its neighbouring .xmp belongs to another program",
        "仅 RAW —— 烘焙好的 PNG/TIFF 没有 Lightroom 边车约定，旁边的 .xmp 属于别的程序"),
    ("A .xmp already sits beside this photo (Lightroom's own, or an earlier copy) — clicking again replaces it",
        "这张照片旁已有 .xmp（Lightroom 自己的，或早先复制的）—— 再点一次会替换它"),
    (".xmp written beside the photo → {path}", ".xmp 已写到照片旁 → {path}"),
    ("a .xmp already sits beside this photo ({path}) — click again to replace it",
        "这张照片旁已有 .xmp（{path}）—— 再点一次会替换它"),
    (" · Lightroom gets no slider, curve or mask from this develop, so the slider and curve adjustments already in that file are set back to neutral",
        " · 这份显影没有给 Lightroom 的滑杆、曲线或蒙版调整，那个文件里已有的滑杆和曲线调整会回到中性"),
    ("the .xmp could not be delivered: {err}", "无法写出 .xmp：{err}"),
    ("AI denoise before developing, at the Export denoise strength below — a RAW on its sensor mosaic, an already-rendered image through its own denoiser — for high-ISO / astro (slow, GPU; needs the python sidecar). Batch render skips it, and so does a ◈ Denoised card, whose master is already denoised.",
        "显影前按下方的导出降噪强度做 AI 降噪——RAW 在 RAW 原始数据上、已成像的图走它自己的去噪模型——高 ISO/星空（慢，GPU；需 python 边车）。批量渲染不含此项；◈ 去噪原片变体也不再做，它的母图已经去噪。"),
    // The checkbox's OWN dial (2026-09-13) — its own state and key; the
    // Detail fold's 「AI denoise strength」 does not reach it.
    ("Export denoise strength", "导出降噪强度"),
    ("Export AI denoise strength, independent of the Detail section. On a RAW, the dial removes luminance grain after demosaic in linear light; the default targets Lightroom Denoise 50. Higher is cleaner, 100% is the complete network output. Every positive strength keeps clean colour; exactly 0% leaves the input untouched. Already-rendered images (JPEG, PNG, TIFF, a retouched or AI result) use a different denoiser with its own 50% default. Double-click to reset this source type.", "导出一节的 AI 降噪强度，与细节一节独立。RAW 上这把滑杆在去马赛克后以线性光去除亮度颗粒，默认值以 Lightroom 降噪 50 为参照。调高更干净，100% 是网络的完整输出。任何正强度均保留干净的颜色，恰好 0% 则保持原片不变。已成像的图（JPEG、PNG、TIFF，或修饰/AI 结果）用另一个去噪模型，独立默认值为 50%。双击重置当前源类型的强度。"),
    ("All regions", "全部区域"),
    ("Midtones", "中间调"),
    ("Global", "全局"),
    ("Temp shift", "色温偏移"),
    ("Tint shift", "色调偏移"),
    ("Brush size", "笔刷大小"),
    ("Clear crop", "清除裁剪"),
    ("＋ Radial", "＋ 径向"),
    ("Delete this mask (its stack order shifts the ones below)", "删除此蒙版（其后的蒙版层序会前移）"),
    ("Crop — drag corners/edges to resize, inside to move, outside to rotate · Esc to exit",
        "裁剪 — 拖角/边把手调整，框内拖动移动，框外拖动旋转拉直 · Esc 退出"),
    ("Linear gradient — drag from the fully-applied side to the unaffected side (Shift = axis lock) · Esc to exit",
        "线性渐变 — 从完全应用的一侧拖到不受影响的一侧（Shift = 锁轴）· Esc 退出"),
    ("Radial gradient — drag to draw an elliptical area · Esc to exit",
        "径向渐变 — 拖拽画出椭圆区域 · Esc 退出"),
    ("WB eyedropper — click a spot that should be neutral grey/white · Esc to exit",
        "WB 吸管 — 点击应为中性灰/白的位置 · Esc 退出"),
    ("Color range — click the color to pick in the image · Esc to exit",
        "颜色范围 — 点击图中要选取的颜色 · Esc 退出"),
    ("Point Color eyedropper — click the colour to adjust · Esc to exit",
        "点颜色吸管 — 点击要调整的颜色 · Esc 退出"),
    ("Stamp — Alt+click to set the source · drag to brush the area to cover · Esc to exit",
        "图章 — Alt+点击取源点 · 拖动涂要覆盖的区域 · Esc 退出"),
    ("Brush — paint the area to remove or fill · Esc to exit",
        "画笔 — 涂抹要移除/填充的区域 · Esc 退出"),
    ("Brush — paint the area to heal · Esc to exit",
        "画笔 — 涂抹要修复的区域 · Esc 退出"),
    ("Brush — paint the area to clone over · Esc to exit",
        "画笔 — 涂抹要克隆覆盖的区域 · Esc 退出"),
    ("Brush — paint the area to adjust · Esc to exit",
        "画笔 — 涂抹要调整的区域 · Esc 退出"),
    ("⎘ Enter stamp", "⎘ 进入图章"),
    ("Arm the stamp: Alt+click samples a source, the brush paints the target; your painted mask survives",
        "启用图章：Alt+点击取源，画笔涂目标区；已涂的画笔蒙版会保留"),
    ("Copy the sampled source over the brushed area verbatim (feathered edges, no tone matching) — local compute",
        "把取样源原样盖到涂抹区（羽化边缘，不做色调匹配）——本地计算"),
    ("Regenerate ONLY the painted area — from your prompt, or as a removal when the prompt is empty (gpt-image API call — costs per image); the model sees this card's picture without its manual layer and its lens blur, and the result is a fill layer over the base layer — the card's own pixels stay as they are",
        "只重生成涂抹区——按提示词，提示词留空则按移除（gpt-image API 调用，按图计费）；模型收到的是这个变体不含手动层和镜头虚化的画面，结果作为填充图层盖在底层之上——变体自己的像素不变"),
    ("The analysis model finds small dust spots / blemishes (an AI call), then each is healed from surrounding REAL pixels — never generated",
        "分析模型自动找出小灰尘/瑕疵（AI 调用），逐个用周围真实像素修复——绝不生成"),
    ("Heal the brushed area from surrounding real pixels — local compute, no API",
        "用周围真实像素修复涂抹区——本地计算，无 API"),
    ("● Unsaved edits", "● 未保存的编辑"),
    ("Enter · save every listed develop, then quit", "Enter · 保存列出的全部显影后退出"),
    ("{n} other variant(s) hold edits — 「Save all」 saves each photo's whole variant strip along with its develop.",
        "还有 {n} 个变体存有编辑——「全部保存」会连同每张照片的整条变体带一起保存。"),
    ("Quit WITHOUT saving — these edits are gone for good", "不保存直接退出——这些编辑将永久丢失"),

    // ── Round-3 audit batch (new / reworded user-facing strings) ─────────────
    ("no photos found in this folder", "此文件夹中没有找到照片"),
    ("AI「{what}」mask refreshed — the existing mask now uses the new selection (its sliders still apply)",
        "AI「{what}」蒙版已刷新——原有蒙版改用新的选区（其滑杆设置仍然生效）"),
    ("this card's saved master could not be loaded — showing the photo without it for now; the card keeps its link to the master, and saving keeps the link too",
        "这个变体存下的母版加载不了——先显示照片本身；它仍然记着这个母版，保存时也会保留"),
    ("the saved retouch master could not be read — opened the photo without it; saving drops the broken link",
        "保存的修饰母版读不出来——打开的是没有它的照片；保存时会去掉这条失效的记录"),
    // 2026-11-18: the door's repair of strips that lost a card's kind.
    ("This photo's variant list was repaired: {what} — Ctrl+S saves it this way",
        "这张照片的变体已修好：{what}——按 Ctrl+S 按现在的样子保存"),
    ("an empty copy of the ▣ Original variant was removed", "去掉了一张空的「▣ 原片」副本"),
    ("a variant was given back its kind 「{kind}」", "一个变体恢复成了「{kind}」"),
    // 2026-11-18: a variant that owns an image (✨ ✎ ◈ ▦) whose word was
    // recorded but whose image never was.
    ("this variant's own image is missing from the store — it shows the photo instead; delete the variant if you no longer need it",
        "这个变体自己的图不在了——现在显示的是照片本身；不需要的话可以删掉这个变体"),
    ("loading this variant's retouched master… (showing the source develop meanwhile)",
        "正在载入该变体的修饰母版…（期间显示原片显影）"),
    ("this variant's saved master could not be loaded ({err}) — showing the un-retouched source develop instead",
        "该变体已保存的母版无法加载（{err}）——改为显示未修饰的原图显影"),
    ("the ▣ Original card's retouch master {path} was deleted — the card now works from the photo file itself (Ctrl+S saves that)",
        "▣ 原片变体用的修饰母版 {path} 已被删除——这个变体改回直接用照片文件本身（Ctrl+S 保存这一改动）"),
    ("saved, but {n} variant(s) still count as unsaved — the window stays open; please report this",
        "已保存，但仍有 {n} 个变体计为未保存——窗口保持打开；请反馈此问题"),
    ("mask area redrawn — its existing adjustments now apply to the new area",
        "蒙版区域已重画——原有调整现作用于新区域"),
    (" · NOT persisted: saving the develop failed ({err}) — Ctrl+S to save explicitly",
        " · 未持久化：保存显影失败（{err}）——用 Ctrl+S 显式保存"),
    ("edits saved under an older spelling of this photo's path were adopted ({path})",
        "已收编本照片旧路径拼写下保存的显影（{path}）"),
    ("a second saved develop exists at {path} (an older spelling of this photo's path) — it was NOT merged; showing the develop under the photo's true path",
        "检测到另一份保存的显影：{path}（来自本照片路径的旧拼写）——未合并；当前显示的是照片真实路径下的存档"),
    ("Style prompt extracted → filled into the Generate image prompt (saving <stem>.style.txt in the delivery folder failed: {err})",
        "风格提示词已提取 → 已填入「AI 生成出片」提示词（把 <stem>.style.txt 存到成片文件夹失败：{err}）"),
    ("Style prompt extracted → filled into the Generate image prompt",
        "风格提示词已提取 → 已填入「AI 生成出片」提示词"),
    ("opened the first folder — {n} more dropped item(s) ignored",
        "已打开第一个文件夹——其余 {n} 个拖入项已忽略"),
    ("unsupported file type: {path} — {n} more dropped item(s) ignored",
        "不支持的文件类型：{path}——其余 {n} 个拖入项已忽略"),

    // ── Round-9 batch: mask components / brush / raster tools / eye toggle ──
    ("Show/mute this mask without losing its settings",
        "显示/静音此蒙版——设置全部保留"),
    ("Duplicate this mask (bitmap rasters are copied, so the copies stay independent)",
        "复制此蒙版（位图栅格也会复制，两份互不影响）"),
    ("mask limit reached (64) — delete one first", "蒙版已达上限（64）——请先删除一个"),
    ("Angle", "角度"),
    ("Shapes", "形状"),
    ("＋ Add", "＋ 增加"),
    ("－ Subtract", "－ 排除"),
    ("∩ Intersect", "∩ 交叉"),
    ("Add", "增加"),
    ("Subtract", "排除"),
    ("Intersect", "交叉"),
    ("Drag on the image to add a linear shape to THIS mask",
        "在图上拖拽，为「当前蒙版」添加一个线性形状"),
    ("Drag on the image to add an elliptical shape to THIS mask",
        "在图上拖拽，为「当前蒙版」添加一个椭圆形状"),
    ("Drag on the image: the new shape composes onto this mask",
        "在图上拖拽：新形状将合成到当前蒙版上"),
    ("Select this shape: its knobs show on the image and the controls below change it",
        "选中这个形状：图上显示它的手柄，下面的控件改的就是它"),
    ("Delete this shape",
        "删除这个形状"),
    ("Delete this shape: the next shape becomes the first",
        "删除这个形状：下一个形状变成第一个"),
    ("This is the mask's only shape — delete the whole mask instead",
        "这个蒙版只有这一个形状——请删除整个蒙版"),
    ("Can't delete the first shape: the next shape is inverted and can't stay inverted as the first one. Turn its 「Invert」 off first.",
        "删不了第一个形状：下一个形状开着反转，变成第一个后没法保持反转。请先关掉它的「反转」。"),
    ("Shapes compose in order onto the first one. Select a shape to drag its knobs on the image and change it with the controls below. Linear, radial, brush and AI components export to Lightroom; bitmap components have a named loss.",
        "形状按列表顺序合成到第一个形状上。选中一个形状，就能在图上拖它的手柄，并用下面的控件改它。线性、径向、画笔和 AI 组件可写入 Lightroom；位图组件会显示具名损失。"),
    ("shape added to this mask — drag its knobs to adjust; the shape list is under the mask's row",
        "形状已加入此蒙版——拖拽手柄可调整；形状列表在蒙版行下方"),
    ("🖌 Brush", "🖌 笔刷"),
    ("Paint a free-form mask (drag the 「Brush size」 slider, or press [ / ]); 「Apply」 bakes it into a new mask",
        "涂抹绘制自由形状蒙版（拖动下方「笔刷大小」滑杆，或按 [ / ]）；「应用」后生成新蒙版"),
    ("Erase", "擦除"),
    ("Strokes remove from the selection instead of adding",
        "笔画从选区中移除而非添加"),
    // R22-3 (#9): the mask-brush session grew its own Brush size slider, and
    // both sliders drive the one `self.brush` — the tooltip says so.
    ("One radius for every brush: the mask brush and the Fill / Heal / Stamp brush are the same size ([ / ] move it too)",
        "所有画笔共用一个半径：蒙版画笔与填充 / 修复 / 图章的笔刷是同一个大小（[ / ] 也能调）"),
    ("✓ Apply", "✓ 应用"),
    ("🖌 Edit raster", "🖌 编辑栅格"),
    ("Brush-edit this mask: paint adds, 「Erase」 removes, 「Apply」 bakes",
        "笔刷编辑此蒙版：涂抹添加，「擦除」移除，「应用」固化"),
    ("Soften", "柔化"),
    ("Soften the mask boundary one step (bakes a new raster; repeat for more)",
        "柔化蒙版边界一档（生成新栅格；可重复叠加）"),
    ("Expand", "扩展"),
    ("Grow the selection one step (bakes a new raster)",
        "选区外扩一档（生成新栅格）"),
    ("Contract", "收缩"),
    ("Shrink the selection one step (bakes a new raster)",
        "选区内收一档（生成新栅格）"),
    ("Full-res refine", "全分辨率精修"),
    ("Re-cut this mask against the FULL-resolution source (guided filter). Preview-res AI masks smear their boundary at export — this snaps it to real edges. Decodes the full-size source; takes a few seconds.",
        "以「全分辨率」原图重新切割此蒙版（引导滤波）。预览分辨率的 AI 蒙版在导出时边界会发糊——此操作让边界贴合真实边缘。需解码全尺寸原图，耗时数秒。"),
    ("could not load this mask's raster ({err}) — starting from an empty brush canvas",
        "无法加载此蒙版的栅格（{err}）——从空白画布开始"),
    ("Brush mask — paint to select; 「Erase」 removes; 「Apply」 bakes it · Esc cancels",
        "笔刷蒙版——涂抹选取；「擦除」移除；「应用」固化 · Esc 取消"),
    ("nothing painted yet — drag on the image first", "还没有涂抹任何区域——请先在图上拖拽"),
    ("mask raster updated — its adjustments now apply to the edited area",
        "蒙版栅格已更新——其调整现作用于编辑后的区域"),
    ("brush mask created — pull its sliders in 「Local Masks」 (all 0 now, no visible effect yet)",
        "笔刷蒙版已创建——在「局部蒙版」中拉动其滑杆（当前全为 0，尚无可见效果）"),
    ("Brush {n}", "笔刷 {n}"),
    ("could not save the brush mask ({err})", "笔刷蒙版保存失败（{err}）"),
    ("could not edit this mask's raster ({err})", "蒙版栅格编辑失败（{err}）"),
    ("the raster-edit brush session ended — you selected another mask; its unbaked strokes were discarded",
        "栅格编辑笔刷会话已结束——你选中了另一个蒙版，未固化的涂抹已丢弃"),
    ("the mask-brush session ended — the canvas pixels underneath were replaced, so its strokes no longer line up",
        "蒙版笔刷会话已结束——其下方的画布像素已被替换，涂抹不再对齐"),
    ("the mask-brush session ended — its unbaked strokes were discarded",
        "蒙版笔刷会话已结束——未固化的涂抹已丢弃"),
    ("the AI result took the selection — a brush session on another mask ended; its unbaked strokes were discarded",
        "AI 结果选中了它的蒙版——另一蒙版上的笔刷会话已结束，未固化的涂抹已丢弃"),
    ("Refining the mask to full resolution (decoding the full-size source) …",
        "正在将蒙版精修到全分辨率（解码全尺寸原图）……"),
    ("this source is {w}×{h} — a full-resolution refined mask would exceed the mask budget and could never be read back",
        "该原图为 {w}×{h}——全分辨率精修蒙版会超出蒙版预算，之后无法读回"),
    ("mask refined to full resolution — boundaries now follow the source's own edges",
        "蒙版已精修到全分辨率——边界现贴合原图自身边缘"),
    ("the mask changed while refining — the result was saved at {path} but not applied",
        "精修期间蒙版发生了变化——结果已保存在 {path}，但未应用"),
    ("mask refine failed", "蒙版精修失败"),
    ("Mask brush — paint to select · 「Erase」 removes · 「Apply」 bakes · Esc cancels",
        "蒙版笔刷——涂抹选取 · 「擦除」移除 · 「应用」固化 · Esc 取消"),
    // ── R25 P1: the import-side loss line (`util::xmp_import_line`) ──────────
    // Replaces 「{n} Lightroom mask(s) (brush/AI/depth) have no engine
    // equivalent…」, which counted refusals back when EVERY Lightroom mask was
    // one. The masks import now; these name what did not come with them.
    // Every glyph below was checked against the shipped CJK subset before it
    // was written — 「旋」「混」「域」「附」「杆」 all resolve; the whole-chain gate
    // (`embedded_fonts_cover_every_ui_symbol`) is what catches a tofu.
    ("Imported {n} Lightroom mask(s), {m} feature(s) not modelled",
        "已导入 {n} 个 Lightroom 蒙版，{m} 项未建模"),
    ("Rotation angle", "旋转角度"),
    // R25 P5, the import twin of the export line's angle-naming head. Same
    // fallback rule: the bare label above serves a rotation whose angle we
    // could not read (`util::rotation_degrees`).
    ("Rotation {a}° read as 0 (frame size unknown)",
        "旋转 {a}° 按 0 读入（画幅尺寸未知）"),
    ("Blend mode", "混合模式"),
    ("Extra shapes", "附加形状"),
    // R27 Batch-4 (L-08) / R29 Batch-6b. Import twin of the export line above —
    // the strokes, their dab streams and the group's blend mode all arrive and
    // round-trip, and the alpha kernel that used to be missing was MEASURED, so
    // the mask is drawn. What the label must still refuse to imply is that the
    // alpha came from Lightroom.
    ("Brush mask (drawn from our measured model)", "画笔蒙版（本机实测模型渲染）"),
    // Two sentences, not one, because they are two different states: the mask
    // rendered from OUR alpha, or it rendered nothing at all. Collapsing them
    // would let a failed model run read as a successful approximation.
    ("AI mask (re-derived locally, not Adobe's raster)",
        "AI 蒙版（本机重算，非 Adobe 原栅格）"),
    ("AI mask (carried, not yet re-derived)", "AI 蒙版（已带走，尚未重算）"),
    ("Range mask (from Lightroom)", "范围蒙版（来自 Lightroom）"),
    // R25 P6: the four local point curves are modelled now, so this verdict
    // no longer means "not supported" — it means the sidecar's own curve did
    // not parse. The key moved with the meaning rather than staying a phrase
    // that reads as a missing feature.
    ("Local point curve (unreadable)", "局部点曲线（无法读取）"),
    ("Unmodelled slider", "未建模的滑杆"),
    ("AI / brush masks cannot be imported — Lightroom recomputes them from a digest",
        "AI / 画笔蒙版无法导入 —— Lightroom 会自行重新计算"),
    // NOT in the design's eight: the reader keeps TWO drop verdicts, and
    // labelling 「values we can read but that are past the model」 as an
    // AI/brush mask would be a sentence that lies. A subtract-only component
    // (`crs:MaskValue="0"`) and an exposure past ±5 EV both land here.
    ("Beyond this engine's model", "超出本引擎的模型"),

    // ── Round-10 batch: theme picker (Settings) ──────────────────────────────
    ("Theme", "主题"),
    ("Dark", "深灰"),
    ("Warm ink", "暖墨"),
    ("Cool blue", "冷蓝"),
    ("Accent colour", "强调色"),
    ("Gold", "金"),
    ("Teal", "青"),
    ("Coral", "珊瑚"),
    ("Violet", "紫"),
    ("Light", "浅色"),

    // ── Round-12 L12#2B: deterministic-rationale note templates ──────────────
    // Each en key is BYTE-IDENTICAL to its `autoshade::rationale::keys` const
    // (the audit extracts that module and this table must cover it). The zh
    // value must keep the exact {placeholder} multiset — the placeholder gate
    // checks it.
    ("Reverse-fit from a target rendition (statistical match; the target is not \
      pixel-aligned, so local masks and per-band hue rotation are not recovered): luma-CDF \
      → tone sliders + residual tone curve, chroma → saturation, per-band colour mixer, \
      per-channel cast curves. Residual look error {err_before} → {err_after}.",
        "从目标成品反推（统计匹配；目标未像素对齐，故局部蒙版与分色相的色相旋转无法恢复）：亮度 CDF → 影调滑杆 + 残差影调曲线，色度 → 饱和度，逐色带颜色混合器，逐通道色偏曲线。剩余观感误差 {err_before} → {err_after}。"),
    ("Reverse-fit from a target rendition (statistical match; the target is not \
      pixel-aligned, so local masks and per-band hue rotation are not recovered): luma-CDF \
      → tone sliders (no residual curve), chroma → saturation, per-band colour mixer, \
      per-channel cast curves. Residual look error {err_before} → {err_after}.",
        "从目标成品反推（统计匹配；目标未像素对齐，故局部蒙版与分色相的色相旋转无法恢复）：亮度 CDF → 影调滑杆（无残差曲线），色度 → 饱和度，逐色带颜色混合器，逐通道色偏曲线。剩余观感误差 {err_before} → {err_after}。"),
    ("Reverse-fit from a target rendition (paired robust match on corresponding \
      pixels; local masks are still not solved; per-band hue rotation is solved from the paired pixels): robust paired \
      luma regression → tone sliders + residual tone curve, chroma → saturation, \
      per-band colour mixer, per-channel cast curves. Residual look error {err_before} → {err_after}.",
        "从目标成品反推（对应像素稳健配对匹配；局部蒙版仍不解算；分色相的色相旋转按成对像素解算）：稳健配对亮度回归 → 影调滑杆 + 残差影调曲线，色度 → 饱和度，逐色带颜色混合器，逐通道色偏曲线。剩余观感误差 {err_before} → {err_after}。"),
    ("Reverse-fit from a target rendition (paired robust match on corresponding \
      pixels; local masks are still not solved; per-band hue rotation is solved from the paired pixels): robust paired \
      luma regression → tone sliders (no residual curve), chroma → saturation, \
      per-band colour mixer, per-channel cast curves. Residual look error {err_before} → {err_after}.",
        "从目标成品反推（对应像素稳健配对匹配；局部蒙版仍不解算；分色相的色相旋转按成对像素解算）：稳健配对亮度回归 → 影调滑杆（无残差曲线），色度 → 饱和度，逐色带颜色混合器，逐通道色偏曲线。剩余观感误差 {err_before} → {err_after}。"),
    (" Paired convergence carried movement through one-sided hue bands \
      [{bands}]: each moved pixel was individually vouched (robust \
      weight, hue-coherent with the global edit) and moved toward its own \
      paired target pixel; unvouched pixels kept the veto.",
        " 配对收敛携带移动穿过单侧色相带 [{bands}]：每个被移动的像素都逐一获得担保（稳健权重、与全局编辑色相相干），并向其自身的配对目标像素靠近；未获担保的像素维持否决。"),
    (" Paired robust fit: {pct}% of the comparable pixels disagreed with any \
      single global develop of this source (concentrated in [{ranges}]) and \
      were down-weighted before the controls were solved.",
        " 配对稳健拟合：{pct}% 的可比像素与本源图的任何单一全局显影都不一致（集中在 [{ranges}]），已在求解控件前降权。"),
    (" Zoned {label} robust fit down-weighted {pct}% of the overlapping pixels \
      as content the two zones do not share (concentrated in [{ranges}]).",
        " 分区 {label} 稳健拟合将 {pct}% 的重叠像素降权：两区并不共有这部分内容（集中在 [{ranges}]）。"),
    ("Reverse-fit Atmosphere mode (structural divergence D={d}): the target's \
      structure cannot be reconstructed by develop controls, so only its atmosphere \
      and overall tone/colour were matched with bounded robust controls. Residual look \
      error {err_before} → {err_after}.",
        "反推氛围模式（结构差异 D={d}）：目标结构无法通过显影控制恢复，因此仅以有界的可靠控制匹配其氛围和整体影调/色调。剩余观感误差 {err_before} → {err_after}。"),
    (" A white balance was solved from the population and then rendered and checked \
      against the target's own 12x8 cell means: only {converged} of the frame moved \
      closer, {diverged} moved away, and {aligned} moved in the direction its own \
      target asks for, so it was returned to as-shot rather than shipped on \
      population evidence alone.",
        " 已从整体证据求解出一次白平衡，渲染后按目标自身的 12x8 单元均值比对：只有 {converged} 的画面更接近目标，{diverged} 反而远离，{aligned} 的移动方向与各自目标要求的方向一致，因此退回相机原始值，不以整体证据独自发布。"),
    (" The fitted white balance was checked against the target's own 12x8 cell means \
      before it shipped: {converged} of the frame moved closer to its target, \
      {diverged} moved away, and {aligned} moved in the direction its own target \
      asks for.",
        " 拟合出的白平衡在发布前已按目标自身的 12x8 单元均值比对：画面的 {converged} 更接近目标，{diverged} 反而远离，{aligned} 的移动方向与各自目标要求的方向一致。"),
    (" The fitted white balance shipped at {share} of the solved move: the full move was \
      refused by the target's own 12x8 cell means ({full}), and at this share \
      {converged} of the frame moved closer to its target, {diverged} moved away, and \
      {aligned} moved in the direction its own target asks for.",
        " 拟合出的白平衡按求解移动的 {share} 发布：完整移动被目标自身的 12x8 单元均值拒绝（{full}），按此份额则画面的 {converged} 更接近目标，{diverged} 反而远离，{aligned} 的移动方向与各自目标要求的方向一致。"),
    (" The region's own cells carried movement through one-sided hue bands \
      [{bands}]: those pixels are re-synthesised and have no paired counterpart, so \
      admission was asked of the target's 12x8 cell means instead — {converged} of \
      the frame moved closer, {diverged} moved away, and {aligned} moved in the \
      direction its own target asks for. Pixels in cells that did not converge kept \
      the veto.",
        " 由区域自身的单元担保像素穿过单侧色相带 [{bands}]：这些像素是重新合成的，没有可配对的对应像素，因此改由目标自身的 12x8 单元均值裁定准入 —— 画面的 {converged} 更接近目标，{diverged} 反而远离，{aligned} 的移动方向与各自目标要求的方向一致。未收敛单元内的像素仍保留否决。"),
    (" Structural reading: D {fine} at pixel scale, {coarse} at layout scale — the \
      pixel-scale reading holds, so this solve paired source pixel with target pixel.",
        " 结构读数：像素尺度 D {fine}，布局尺度 {coarse}——像素尺度读数成立，因此本次求解按源像素对目标像素配对。"),
    (" Structural reading: D {fine} at pixel scale, {coarse} at layout scale — the \
      pixel-scale reading does not hold, so only cell statistics were paired and never \
      individual pixels.",
        " 结构读数：像素尺度 D {fine}，布局尺度 {coarse}——像素尺度读数不成立，因此只配对单元统计量，不配对单个像素。"),
    (" The pixel-scale reading is {margin} from the {line} mode threshold: this pair \
      chose between the full solve and Atmosphere mode by that margin.",
        " 像素尺度读数距离 {line} 的模式阈值只有 {margin}：本组图像就是以这个差值在完整求解与氛围模式之间做的选择。"),
    (" NOTE: the fitted recipe still renders far from the target \
      (residual {err_after}) — this look exceeds what global \
      sliders can express; consider the AI variant itself or a zoned \
      edit.",
        " 注意：拟合配方的渲染结果仍与目标相距较远（残差 {err_after}）——此风格超出全局滑杆的表达范围；可考虑直接使用 AI 变体或分区编辑。"),
    (" Saturation demand exceeded the model cap (±60).",
        " 饱和度需求超出模型上限（±60）。"),
    (" Atmosphere-mode saturation demand exceeded its conservative cap (±{cap}).",
        " 氛围模式的饱和度需求超出其更低上限（±{cap}）。"),
    (" Atmosphere-mode confidence is capped at {cap} because develop controls cannot \
      recreate the divergent structure.",
        " 由于显影控制无法重建差异结构，氛围模式的置信度上限为 {cap}。"),
    (" Atmosphere controls were read on population evidence; structural withholding \
      of luma ranges [{luma_ranges}] and hue bands [{hue_bands}] applies to the \
      residual, zone and detail fits, not to the bounded atmosphere controls.",
        " 氛围控制依据整体证据读取；结构性保留的明度范围 [{luma_ranges}] 和色相带 [{hue_bands}] 仅适用于残差、区域和细节拟合，不适用于有界氛围控制。"),
    (" Reverse-fit strength {pct}% set how far weak evidence could move the sliders.",
        " 反推强度 {pct}% 决定了证据不足时滑杆可移动的幅度。"),
    (" Fit refused: the source or target frame has no tonal variation (blank or single-tone), so a statistical match would produce a constant tone map — no recipe was fitted.",
        " 拟合已拒绝：源图或目标图没有影调变化（空白或单色画面），统计匹配只会产生恒定影调映射——未生成拟合配方。"),
    (" The full fit rendered farther from the target than the untouched \
      source at every saturation level — returning a NEUTRAL recipe \
      (do-no-harm terminal case); this look is outside the global \
      model's reach.",
        " 全强度拟合在每个饱和度档位上都比未处理原图离目标更远——返回中性配方（不伤害原则的终止情形）；此风格在全局模型能力之外。"),
    (" The tone sliders were withheld: rendered, they did not bring the frame's tones closer \
      to the target's than the untouched source's by the objective's own rounding (tonal \
      reading {before} → {after}), so the tone stage shipped nothing and the stages after it \
      solved from the untoned frame.",
        " 影调滑杆暂不调整：渲染后它们没有让画面的影调比未动的原图更接近目标，差距不超过目标函数自身的舍入量（影调读数 {before} → {after}），因此影调一级不发布任何东西，后面各级从未调影调的画面继续求解。"),
    (" The residual tone curve was withheld: rendered on top of the sliders it did not bring \
      the frame's tones closer to the target's by the objective's own rounding (tonal \
      reading {before} → {after}), so the sliders ship without it.",
        " 残差影调曲线暂不调整：叠在滑杆之上渲染后它没有让画面的影调更接近目标，差距不超过目标函数自身的舍入量（影调读数 {before} → {after}），因此滑杆不带曲线发布。"),
    (" These controls were set back to zero, because each earned less than the objective's \
      own rounding against its own absence: {controls}.",
        " 以下控件已归零：每一个相对于不加它的配方带来的改善，都不到目标函数自身的舍入量：{controls}。"),
    (" Saturation was pulled back from the chroma-matched {sat_fitted} \
      to {sat_now} after the full-strength fit rendered farther from the \
      target than the untouched source (do-no-harm check).",
        " 饱和度已从色度匹配的 {sat_fitted} 回撤至 {sat_now}：全强度拟合的渲染结果比未处理原图离目标更远（不伤害检查）。"),
    (" Colour-cast curves were withheld: they would have re-hued a \
      region of the frame (pixel-aligned hue-damage gates).",
        " 色偏曲线已被扣留：它们会使画面某区域变色（像素对齐的色相损伤门）。"),
    (" Deep reverse-fit: the visual reviewer scored the plain solve \
      {score1}/100, so one guided retry was bought ({action}); it \
      re-scored {score2}/100 and was kept (a lower score would have been \
      discarded).",
        " 深度反推：视觉复查给未加提示的解打了 {score1}/100，于是换来一次按提示的重试（{action}）；重试复查得 {score2}/100，已采用（分数更低会被丢弃）。"),
    // ── R23-6: the reverse-fit honesty batch + the joint value-range family ──
    (" The colour stage produced NOTHING: the per-channel cast curves it \
      fitted did not improve the look by a clear enough margin to earn \
      the risk of dragging every region, so they were rejected and this \
      fit carries tone and saturation only.",
        " 色彩环节什么也没有产出：它拟合出的逐通道色偏曲线对观感的改进幅度不明显，不值得让整幅画面的每个区域都被拖动，因此被拒绝——本次反推只有影调与饱和度。"),
    (" Joint distribution check (luminance × chroma value ranges, {n} of \
      them carried evidence on both sides): area-weighted mismatch \
      {weighted}, worst range {worst} in {label}. These are VALUE ranges, \
      not areas of the picture — their pixels are spread over the whole \
      frame.",
        " 联合分布检查（亮度 × 色度值域桶，其中 {n} 个在两侧都有充分证据）：按覆盖比例计算的失配 {weighted}，最差值域 {worst}（{label}）。这些是数值区间而不是画面上的区域——桶内像素分布在整幅画面各处。"),
    (" The fit tried the supported controls but did not reach the target: \
      the two images still differ inside matching value ranges, which the \
      single residual number above cannot show; treat this fit as a starting \
      point, not a match.",
        " 拟合尝试了有证据支持的控制项，但仍未达到目标：两张图在相同的数值区间内仍有差异，而上面的单一残差数字显示不出这一点；请把本次反推当作起点，而不是匹配结果。"),
    (" The fit withheld supported movement because the evidence was one-sided, \
      so this result is deliberately farther from the target; this is a \
      refusal, not a miss.",
        " 拟合暂不移动有证据支持的控制项，因为证据只在一侧，所以结果有意更远离目标；这是拒绝，不是未命中。"),
    (" (the refusal came from the joint distribution check, not the \
      residual: the fitted recipe pushed the value ranges further apart \
      than leaving the photo alone)",
        " （这次拒绝来自联合分布检查而非残差：拟合配方让各数值区间比不做任何处理时相距更远）"),
    (" (the joint distribution check found no value range with enough \
      evidence on both sides, so it has no opinion on this pair; confidence \
      remains capped by the pair's shared-evidence identifiability)",
        " （联合分布检查没有找到两侧都有足够证据的数值区间，因此它对本配对没有意见；置信度仍受配对共享证据可识别性上限约束）"),
    (" Fit refused because the evidence contradicted the proposed correction: the measurable value ranges moved farther apart, so the recipe was reset to the untouched calibration.",
        " 证据与拟议修正相矛盾：可测量的数值区间变得更加分离，因此配方已重置为未处理的调校基础。"),
    (" Fit withheld because nothing measurable was available here: no shared value range had enough evidence on both sides, so no correction was fitted.",
        " 未找到可测量的共享证据：没有任何数值区间在两侧拥有足够证据，因此未拟合任何修正。"),
    (" Detail evidence fitted clarity {clarity} and texture {texture} within the +/-20 budget; their high-frequency reading used only identifiable pixels.",
        " 细节证据在 +/-20 限额内拟合了清晰度 {clarity} 和纹理 {texture}；高频测量仅使用可识别像素。"),
    (" Detail controls were withheld: two-sided structural and luma-range evidence did not support a safe global detail move, so clarity and texture were not moved.",
        " 细节控制暂不调整：两侧结构与亮度范围的证据不足，因此未移动清晰度与纹理。"),
    (" Per-band colour mixer (saturation, luminance and hue from the paired pixels' own changes where the frame pairs; saturation and luminance from each band's own population, and no hue, where it does not): [{moved}]. Bands left neutral for want of two-sided population evidence: [{refused}].",
        " 逐带颜色混合器（画面能逐像素配对时，饱和度、明度和色相都按成对像素自身的变化求解；不能配对时，饱和度与明度按各色带自身的人口统计求解，不解色相）：[{moved}]。因两侧人口证据不足而保持中性的色带：[{refused}]。"),
    (" Hue bands [{bands}] were one-sided on the pair as it arrived and are two-sided on \
         the render this stage solved from; the target's own cell means vouched that the \
         earlier stages moved those pixels toward it, so the bands were admitted rather \
         than left neutral.",
        " 色相带 [{bands}] 在图像对进入时是单侧的，而在本阶段求解所依据的渲染上已是双侧；目标自身的单元均值担保了先前各阶段已把这些像素推向目标，因此这些带被采用，而非保持中性。"),
    (" The colour grade carries the part of the paired colour change that differs by brightness, which no white balance can: \
      shadows {shadows}, midtones {midtones}, highlights {highlights}.",
        " 颜色分级承担了配对颜色变化中随亮度而不同的部分，这是任何白平衡都做不到的：阴影 {shadows}，中间调 {midtones}，高光 {highlights}。"),
    (" The grade was held at this strength's ceiling, Saturation {ceiling} per wheel; the paired pixels asked for up to {asked}. A higher reverse-fit strength lets it move further.",
        " 颜色分级被限制在当前强度的上限：每个色轮饱和度 {ceiling}；成对像素要求的最大值为 {asked}。调高反推强度可让它走得更远。"),
    (" The per-band colour move was given back: applying it did not leave the frame closer to the target, so every band returned to neutral.",
        " 逐带颜色调整已交还：应用后画面并未更接近目标，因此所有色带恢复中性。"),
    (" The per-band colour move was given back: it would have carried pixels through hue bands no two-sided evidence covers, and blind movement is vetoed rather than shipped.",
        " 逐带颜色调整已交还：它会让像素穿过没有两侧证据覆盖的色相带，盲目移动会被否决而不会交付。"),
    (" Evidence gating withheld luma ranges [{luma_ranges}] and hue bands [{hue_bands}]. One-sided [{one_sided}] is UNMEASURABLE, not equal, so it vetoed movement. Sparse on both sides [{sparse}] was excluded from estimation but did not veto a move. Structurally divergent [{divergent}] also vetoed movement.",
        " 证据门控暂不调整亮度 [{luma_ranges}] 和色相 [{hue_bands}]，单侧范围 [{one_sided}] 无法测量，两侧证据稀疏 [{sparse}]，结构差异范围 [{divergent}] 也被阻止。"),
    (" Zoned {label} colour controls withheld: they would move zero-evidence hue bands [{hue_bands}]. Those bands were not adjusted blindly.",
        " 分区 {label} 的色彩控件暂不调整：它们会移动零证据的色相 [{hue_bands}]，因此未盲目调整。"),
    (" Zoned {label} tone controls withheld: they would move zero-evidence luma ranges [{luma_ranges}]. Those ranges were not adjusted blindly.",
        " 分区 {label} 的影调控件暂不调整：它们会移动零证据的亮度范围 [{luma_ranges}]，因此未盲目调整。"),
    (" Zoned {label} colour controls withheld: they would move zero-evidence hue bands [{hue_bands}], and this region's pixels are not each other's counterparts, so the target's own 12x8 cell means were asked instead — and did not vouch the move either ({cells}). Those bands were not adjusted blindly.",
        " 分区 {label} 的色彩控件暂不调整：它们会移动零证据的色相 [{hue_bands}]，而该区域的像素与目标像素并非逐一对应，于是改由目标自身的 12x8 单元均值裁定 —— 也没有为这次移动担保（{cells}），因此未盲目调整。"),
    (" Zoned {label} tone controls withheld: they would move zero-evidence luma ranges [{luma_ranges}], and this region's pixels are not each other's counterparts, so the target's own 12x8 cell means were asked instead — and did not vouch the move either ({cells}). Those ranges were not adjusted blindly.",
        " 分区 {label} 的影调控件暂不调整：它们会移动零证据的亮度范围 [{luma_ranges}]，而该区域的像素与目标像素并非逐一对应，于是改由目标自身的 12x8 单元均值裁定 —— 也没有为这次移动担保（{cells}），因此未盲目调整。"),
    (" Zoned {label} colour controls shipped on REGION evidence: the pixel-scale reading withholds hue bands [{hue_bands}] because this region's texture was re-synthesised, so the move was rendered and put to the target's own 12x8 cell means over the zone — {converged} of the region moved closer, {diverged} moved away, and {aligned} moved in the direction its own target asks for.",
        " 分区 {label} 的色彩控件按区域证据发布：像素尺度的读数因该区域纹理是重新合成的而暂不调整色相 [{hue_bands}]，于是把这次移动渲染出来，交由目标自身在该分区上的 12x8 单元均值裁定 —— 区域的 {converged} 更接近目标，{diverged} 反而远离，{aligned} 的移动方向与各自目标要求的方向一致。"),
    (" Zoned {label} tone controls shipped on REGION evidence: the pixel-scale reading withholds luma ranges [{luma_ranges}] because this region's texture was re-synthesised, so the move was rendered and put to the target's own 12x8 cell means over the zone — {converged} of the region moved closer, {diverged} moved away, and {aligned} moved in the direction its own target asks for.",
        " 分区 {label} 的影调控件按区域证据发布：像素尺度的读数因该区域纹理是重新合成的而暂不调整亮度范围 [{luma_ranges}]，于是把这次移动渲染出来，交由目标自身在该分区上的 12x8 单元均值裁定 —— 区域的 {converged} 更接近目标，{diverged} 反而远离，{aligned} 的移动方向与各自目标要求的方向一致。"),
    (" Zoned {label} tinted toward {hue}° at {amount}: read from {n} paired pixels, {neutral} of them neutral, clouds and sky alike — one shift of every pixel's chroma toward one hue, strongest in the midtones and leaving lightness alone, lands the zone's neutral and coloured pixels together, where per-channel gains solved from the zone's mean push the two apart. One-sided hue bands [{hue_bands}] did not veto it, because its hue and amount were read from the pairs on both sides of them; it passed the quality, acceptance and boundary gates like every colour move, and replaced the plain colour solve because it landed the zone closer pixel by pixel.",
        " 分区 {label} 向 {hue}° 做颜色染色，强度 {amount}：由 {n} 个配对像素读出，其中 {neutral} 个是中性像素，云和天空一起读——把每个像素的色度向同一色相推一次，中间调推得最多、明暗不动，让分区里中性与有色像素一起落到目标上，而按分区均值求出的分通道增益会把这两类像素推向两边。单侧色相段 [{hue_bands}] 没有否决它，因为它的色相和强度是从这些色段两侧的配对像素一起读出的；它和所有颜色调整一样通过了画质、验收与边界门，并因逐像素更接近目标而取代了普通的颜色求解。"),
    (" Zoned {label} colour controls shipped on PAIRED evidence through one-sided hue bands [{hue_bands}]: this region's pixels are each other's counterparts, and each moved pixel was individually vouched (robust weight) and moved toward its own paired target pixel; unvouched pixels kept the veto.",
        " 分区 {label} 的色彩控件按配对证据发布，穿过单侧色相带 [{hue_bands}]：该区域的像素与目标像素逐一对应，每个被移动的像素都逐一获得担保（稳健权重），并向其自身的配对目标像素靠近；未获担保的像素维持否决。"),
    (" Zoned {label} tone was solved at CELL scale: this zone's own structural reading is {d}, past the {line} pairing line, so its pixels are not each other's counterparts — the tone came from the zone's own luma distribution rather than from a per-pixel regression, which reads a re-synthesised texture's contrast low.",
        " 分区 {label} 的影调按单元尺度求解：该分区自身的结构读数为 {d}，已越过 {line} 的配对界线，其像素与目标像素并非逐一对应 —— 影调取自该分区自身的亮度分布，而不是逐像素回归，后者会把重新合成的纹理的对比度读低。"),
    (" Zoned {label} tone was solved from the zone's own luma distribution: the per-pixel pairing at D={d} squeezed the zone's spread to {ratio} of the target's (p10–p90 {mapped} vs {target}), below the {floor} floor — a conditional median narrows a loosely paired zone.",
        " 分区 {label} 的影调取自该分区自身的亮度分布：在 D={d} 下逐像素配对把该分区的亮度跨度压到目标的 {ratio}（p10–p90 {mapped} 对 {target}），低于 {floor} 的下限 —— 条件中位数会让配对松散的分区跨度变小。"),
    (" No zoned correction attached: the source and target zone shares differ by more than 2:1, so neither population is a comparable measurement of the same subject.",
        " 未附加任何分区修正：源图与目标的分区占比之比超过 2:1，两侧不是对同一主体的可比测量。"),
    (" This target's look appears to use more {controls} than the reverse-fit \
      could ship (its solution space is exposure/contrast/\
      highlights/shadows/whites/blacks, white balance, a tone curve, one global \
      saturation, clarity/texture, the colour-grade wheels, an evidence-gated \
      per-band colour mixer whose hue is read from paired pixels only, and the \
      three channel curves, each shipping only what its evidence admits) — that \
      part of the look cannot arrive through this route.",
        "此目标的风格似乎需要比反推所能交付的更多的 {controls}；各控制项只交付其证据所允许的部分，因此这部分风格无法通过此路径得到。"),
    (" This target's remaining look appears to need {controls}; Atmosphere mode only \
      solves bounded exposure, white balance, a robust five-point tone curve, \
      saturation, an evidence-gated per-band colour mixer that never rotates hue, \
      and evidence-gated clarity/texture, so that part cannot arrive through this route.",
        "此目标剩余的观感可能需要 {controls}；氛围模式只求解有界曝光、白平衡、稳健五点曲线、饱和度、不旋转色相的证据门控逐带颜色混合器，以及证据门控的细节，因此这部分无法通过此路径得到。"),
    (" WARNING: the reference's proportions do not match this photo's — it \
      was CROPPED, or it is not the same frame. Either way the two \
      distributions are not comparable, because a crop changes which pixels \
      the statistics are taken over. The fit matched them anyway, as it was \
      asked to — treat the result as unreliable.",
        " 警告：参考图与本图的比例不一致——它被裁切过，或者不是同一张。两者都会让两边的分布无法相比，因为裁切会改变统计所覆盖的像素。反推仍按要求做了匹配——结果请视为不可靠。"),
    (" Zoned sky fit unavailable ({e}) — trying the automatic luminance-range fallback.",
        " 分区天空拟合不可用（{e}）——正在尝试自动亮度范围回退。"),
    (" Multi-region semantic corrections refused after the final comparison: the multi-region frame residual {multi} did not earn FIT_QUANT {quant} over the seeded two-region residual {two}, so the byte-identical two-region result was kept. Trialled regions: {regions}.",
        " 多区域语义校正在最终比较后被拒绝：多区域残差 {multi} 相对双区域残差 {two} 的增益未达到 FIT_QUANT {quant}，因此保留字节相同的双区域结果。试验区域：{regions}。"),
    (" Multi-region semantic segmentation unavailable ({e}) — the historical sky/land pass was used instead.",
        " 多区域语义分割不可用（{e}）——改用历史的天空/地面流程。"),
    (" No semantic region cleared the shared support floor on both frames (up to {n} requested) — the historical sky/land pass was used instead.",
        " 没有语义区域在两侧同时达到共享的支持下限（最多请求 {n} 个）——改用历史的天空/地面流程。"),
    (" The {label} region was refused by its boundary-continuity gate ({why}): candidate rim {before} luma, context-charged {charged}, colour {colour} charged {colour_charged}, against ceiling {max} ({transitions} measured transitions).",
        " {label} 区域被其边界连续性门拒绝（{why}）：候选边缘 {before} luma，语境计费读数 {charged}，色彩读数 {colour}、计费后 {colour_charged}，上限 {max}（测得 {transitions} 处过渡）。"),
    (" Zoned fit skipped: no usable sky partition (sky covers {s}% \
      of the source frame, {t}% of the target's).",
        " 分区拟合已跳过：没有可用的天空分割（天空占原图 {s}%、目标图 {t}%）。"),
    (" The {label} zone covers too little of the frame (source {s}%, \
      target {t}%) — skipped.",
        " {label} 区占画面比例过小（原图 {s}%、目标 {t}%）——已跳过。"),
    (" The {label} structural divergence is D={d}; Full zone fit selected.",
        " {label} 区的结构差异为 D={d}；已选择完整分区拟合。"),
    (" The {label} structure cannot be reconstructed by develop controls; \
      matching atmosphere only (D={d}).",
        " {label} 结构无法通过配方恢复，只匹配氛围（D={d}）。"),
    (" Local quality gate passed for {label}: texture ratio {texture}, clipped \
      share {clip_before}% → {clip_after}%.",
        " {label} 区已通过局部质量门：纹理比 {texture}，裁切占比 {clip_before}% → {clip_after}%。"),
    // The detail stage's five sentences (2026-10-21).
    (" Local contrast matched for {label}: texture {texture}, clarity {clarity} (share {k} of the solve). The target's structure pairs with this photo's at r={r_tex} on the texture scale and r={r_cla} on the clarity scale; the render's local contrast went from {tex_before} to {tex_after} of the target's at the texture scale and from {cla_before} to {cla_after} at the clarity scale.",
        " 已为 {label} 区匹配局部对比度：纹理 {texture}、清晰度 {clarity}（取解出值的 {k}）。目标的结构与本图在纹理尺度上的配对相关 r={r_tex}、清晰度尺度 r={r_cla}；渲染的局部对比度在纹理尺度上从目标的 {tex_before} 到 {tex_after}，在清晰度尺度上从 {cla_before} 到 {cla_after}。"),
    (" Local contrast left alone for {label}: the target's fine structure does not sit where this photo's does (paired r={r_tex} on the texture scale, r={r_cla} on the clarity scale, line {min}). A slider can only amplify what the photograph holds, so what the target shows there was drawn in, not developed.",
        " {label} 区的局部对比度未动：目标的细节结构与本图对不上位置（纹理尺度配对相关 r={r_tex}、清晰度尺度 r={r_cla}，门线 {min}）。滑块只能放大照片里已有的东西，目标在那里显示的是画上去的，不是显影出来的。"),
    (" Local contrast already matched for {label} (paired r={r_tex}/{r_cla}; the target asks {beta_tex} of the render's structure at the texture scale and {beta_cla} at the clarity scale).",
        " {label} 区的局部对比度已经匹配（配对相关 r={r_tex}/{r_cla}；目标在纹理尺度上要求渲染结构的 {beta_tex} 倍、清晰度尺度 {beta_cla} 倍）。"),
    (" Local contrast left alone for {label}: the target shows {ratio_tex}x this render's contrast at the texture scale and {ratio_cla}x at the clarity scale, but on the structure the two frames share (paired r={r_tex}/{r_cla}) it asks {beta_tex}x and {beta_cla}x — the difference is not on this photo's structure, and a slider cannot put it there.",
        " {label} 区的局部对比度没动：目标在纹理尺度上显示本图对比度的 {ratio_tex} 倍、清晰度尺度 {ratio_cla} 倍，但在两图共有的结构上（配对相关 r={r_tex}/{r_cla}）只要求 {beta_tex} 倍和 {beta_cla} 倍——差别不在本图的结构上，滑块加不上去。"),
    (" Local contrast not measured for {label}: neither frame carries fine structure there to pair.",
        " {label} 区未量局部对比度：两边在那里都没有可配对的细节结构。"),
    (" Local contrast match for {label} refused by the local-quality gate at every rung of the shrink ladder (solved texture {texture}, clarity {clarity}; paired r={r_tex}/{r_cla}).",
        " {label} 区的局部对比度匹配被局部质量门拒绝，收缩阶梯每一档都没过（解出纹理 {texture}、清晰度 {clarity}；配对相关 r={r_tex}/{r_cla}）。"),
    (" Local contrast match for {label} refused: at every rung of the shrink ladder it would push a band's local contrast past what the evidence allows — the target's at a scale where the structure pairs, this render's own at one where it does not (solved texture {texture}, clarity {clarity}; paired r={r_tex}/{r_cla}).",
        " {label} 区的局部对比度匹配被拒绝：收缩阶梯每一档都会把某个尺度的局部对比度推过证据允许的上限——结构配对的尺度以目标为限，不配对的尺度以本图原有的为限（解出纹理 {texture}、清晰度 {clarity}；配对相关 r={r_tex}/{r_cla}）。"),
    (" Local contrast match for {label} refused: at every rung of the shrink ladder it moved the frame past its drift budget (solved texture {texture}, clarity {clarity}; paired r={r_tex}/{r_cla}).",
        " {label} 区的局部对比度匹配被拒绝：收缩阶梯每一档都让整幅画面超出漂移预算（解出纹理 {texture}、清晰度 {clarity}；配对相关 r={r_tex}/{r_cla}）。"),
    (" Local contrast match for {label} refused: a slider ran to its stop (texture {texture}, clarity {clarity}) with the render's local contrast still at {share} of the target's at that scale — what the target shows there is not what this slider makes (paired r={r_tex}/{r_cla}).",
        " {label} 区的局部对比度匹配被拒绝：滑块已推到头（纹理 {texture}、清晰度 {clarity}），渲染在该尺度的局部对比度仍只有目标的 {share}——目标在那里显示的对比度不是这个滑块能做出来的（配对相关 r={r_tex}/{r_cla}）。"),
    (" Zoned {label} correction dropped by the local-quality texture gate: \
      ratio {ratio} is outside [{min}, {max}].",
        " {label} 区校正被局部质量纹理门弃用：比值 {ratio} 超出 [{min}, {max}]。"),
    (" Zoned {label} correction dropped by the local-quality clipping gate: \
      clipped share {before}% → {after}% (allowed growth {growth} percentage point).",
        " {label} 区校正被局部质量裁切门弃用：裁切占比 {before}% → {after}%（允许增加 {growth}%）。"),
    (" Zoned {label} colour controls withheld by the local-quality gate: with them the zone read texture ratio {ratio} and clipped share {clip_before}% → {clip_after}% (allowed texture [{min}, {max}], clipping growth {growth} percentage point); the tone controls are judged alone.",
        " 分区 {label} 的色彩控件被局部画质门暂不调整：带上它们，该分区的纹理比读作 {ratio}、裁切占比 {clip_before}% → {clip_after}%（允许纹理 [{min}, {max}]、裁切增加 {growth}%）；影调控件单独裁定。"),
    (" Zoned {label} correction attached ({label}-to-{label} moments → \
      local exposure {ev} EV, colour gains [{g0} {g1} {g2}], \
      saturation {sat}): zone residual {before} → {after}. The correction \
      is a BITMAP mask — rendered in-app; the Lightroom sidecar \
      carries the global fit only (classic XMP cannot hold raster \
      masks).",
        " 已附加 {label} 区校正（{label} 对 {label} 矩 → 局部曝光 {ev} EV、色彩增益 [{g0} {g1} {g2}]、饱和度 {sat}）：区残差 {before} → {after}。该校正是位图蒙版——仅应用内渲染；Lightroom 边车只携带全局拟合（经典 XMP 无法承载栅格蒙版）。"),
    // The sky/land pair's own sentence: they DO reach the sidecar now, as
    // Lightroom's own Select Sky. 「非 Adobe 原栅格」 is the load-bearing half,
    // the same one the export loss line carries.
    (" Zoned {label} correction attached ({label}-to-{label} moments → \
      local exposure {ev} EV, colour gains [{g0} {g1} {g2}], \
      saturation {sat}): zone residual {before} → {after}. The correction \
      rides out as Lightroom's own Select Sky mask — Lightroom rebuilds \
      its own sky alpha from it, and the raster shown here is the one \
      AutoShade rendered, not Adobe's.",
        " 已附加 {label} 区校正（{label} 对 {label} 矩 → 局部曝光 {ev} EV、色彩增益 [{g0} {g1} {g2}]、饱和度 {sat}）：区残差 {before} → {after}。该校正以 Lightroom 自有的「选择天空」蒙版写入边车——Lightroom 自行重建天空 alpha；此处的栅格由本机渲染，非 Adobe 原栅格。"),
    (" Note: the {label} zone covers {s}% of the source frame \
      but {t}% of the target's — the compositions differ, so the \
      overall distribution residual stays where the global fit \
      left it.",
        " 注：{label} 区占原图 {s}% 而占目标图 {t}%——两者构图不同，整体分布残差停留在全局拟合的水平。"),
    (" Zoned {label} correction dropped: its own pixels read {own_before} → \
      {own_after}, a gain that must reach FIT_QUANT {quant}, and the frame \
      moved {drift} (a guard: it may rise at most {quant}); zone residual \
      {before} → {after}.",
        " 已弃用 {label} 区校正：本区像素 {own_before} → {own_after}，增益须达到 FIT_QUANT {quant}；全画面变化 {drift}（全画面最多变差 {quant}）；区残差 {before} → {after}。"),
    (" Zoned {label} atmosphere correction dropped: its own pixels read \
      {own_before} → {own_after}, a gain that must reach FIT_QUANT {quant} \
      (and they may not get worse), or the frame moved {drift} (a guard: it \
      may rise at most {quant}); zone residual {before} → {after}.",
        " 已弃用 {label} 区氛围校正：本区像素 {own_before} → {own_after}，增益未达到 FIT_QUANT {quant}（且不得变差），或全画面变化 {drift}（全画面最多变差 {quant}）；区残差 {before} → {after}。"),
    (" The {label} zone already matches the target (zone residual \
      {before}) — no correction needed.",
        " {label} 区已与目标匹配（区残差 {before}）——无需校正。"),
    (" Confidence for this fit comes from the {n} zone correction(s) that \
      were actually accepted (worst zone residual {worst}), not from the \
      frame-wide residual {frame} — a frame-wide distribution cannot \
      judge a zone whose share of the two frames differs.",
        " 本次拟合的置信度来自实际被接受的 {n} 个分区校正（最差区残差 {worst}），而不是来自全画面残差 {frame}——当某个区在两张图中所占比例不同时，全画面分布无法判断它。"),
    (" {label} attached for luminance [{lo}, {hi}] (local exposure {ev} EV, \
      colour gains [{g0} {g1} {g2}], saturation {sat}): band residual \
      {before} → {after}. The sentinel-hosted luminance range is native in \
      the Lightroom sidecar.",
        " 已附加 {label}，亮度 [{lo}, {hi}]（局部曝光 {ev} EV、色彩增益 [{g0} {g1} {g2}]、饱和度 {sat}）：范围残差 {before} → {after}。由全画面 LINEAR 承载的亮度范围会原生写入 Lightroom 边车。"),
    (" Luminance range [{lo}, {hi}] abstained: {reason}.",
        " 亮度范围 [{lo}, {hi}] 已放弃：{reason}。"),
    (" Luminance range [{lo}, {hi}] merged into [{into_lo}, {into_hi}] \
      {why}; both runs have sign {sign}.",
        " 亮度范围 [{lo}, {hi}] 已合并到 [{into_lo}, {into_hi}]（{why}）；两段符号相同，为 {sign}。"),
    (" Range boundary-continuity gate kept {n} correction(s): transition \
      rim {before} to {after} after shared direction-preserving shrink \
      k={k} (budget {max}, {transitions} measured crossings, each read in \
      its own band's selector — luma for a luminance band, chromaticity \
      for a colour band); the delivered tone order, a reading only a \
      luminance band's coordinate carries, falls back by at most \
      {reversal} luma against the {rev_max} allowed.",
        " 范围边界连续性门保留了 {n} 个校正：共享保方向收缩 k={k} 后，过渡边缘由 {before} 变为 {after}（预算 {max}，测得 {transitions} 个交叉，每个都按所属色带自身的选择坐标读取——亮度带读亮度，颜色带读色度）；交付的色调顺序（只有亮度带的坐标才有这个读数）最大回落 {reversal} 亮度（允许 {rev_max}）。"),
    (" Range corrections refused by the boundary-continuity gate: candidate \
      rim {before}, and even zero differential left {after} (budget \
      {max}, {transitions} measured crossings, each read in its own \
      band's selector); the delivered tone order, a reading only a \
      luminance band's coordinate carries, falls back by at most \
      {reversal} luma against the {rev_max} allowed.",
        " 范围校正被边界连续性门拒绝：候选边缘为 {before}，即使差分归零仍为 {after}（预算 {max}，测得 {transitions} 个交叉，每个都按所属色带自身的选择坐标读取）；交付的色调顺序（只有亮度带的坐标才有这个读数）最大回落 {reversal} 亮度（允许 {rev_max}）。"),
    (" {n} range correction(s) dropped by the boundary-continuity gate: \
      candidate rim {before}, and the largest shrink inside budget {max} \
      was k={k}, whose render is byte-identical to the frame without it — \
      reading {after} over {transitions} measured crossings, with the \
      delivered tone order falling back {reversal} luma against the \
      {rev_max} allowed. An inert attachment would occupy the correction \
      budget and \
      disclose a change it did not make.",
        " 边界连续性门丢弃了 {n} 个范围校正：候选边缘为 {before}，预算 {max} 内最大的收缩为 k={k}，其渲染结果与不加该校正的画面逐字节一致——读数 {after}，测得 {transitions} 个交叉，交付的色调顺序回落 {reversal} 亮度（允许 {rev_max}）。无效附加会占用校正预算，并声称做了它并未做的改动。"),
    (" Range corrections refused after the final boundary pass: on their \
      own pixels they read {own_before} → {own_after}, a gain that must reach \
      FIT_QUANT {quant}, and the composed frame moved {global} → {after} (a \
      guard: it may rise at most {quant}), so all {n} range correction(s) \
      were removed.",
        " 最终边界检查后已拒绝范围校正：其自身像素 {own_before} → {own_after}，增益须达到 FIT_QUANT {quant}；合成全画面 {global} → {after}（全画面最多变差 {quant}），因此移除了全部 {n} 个范围校正。"),
    (" Confidence for this fit includes the {n} accepted range \
      correction(s) (worst band residual {worst}); the final frame residual \
      is {frame}.",
        " 本次拟合的置信度包含 {n} 个已接受的范围校正（最差范围残差 {worst}）；最终全画面残差为 {frame}。"),
    (" {label} proposed from the {band} colour band: the mask selects \
      {share}% of the frame within {tol} chromaticity of that band's own \
      mean colour, and the band differs from the target by {residual}.",
        " 已从 {band} 颜色色带提出 {label}：该蒙版选中画面的 {share}%，即与该色带自身平均色的色度距离在 {tol} 以内的像素；该色带与目标相差 {residual}。"),
    (" {label} attached (local exposure {ev} EV, colour gains \
      [{g0} {g1} {g2}], saturation {sat}): band residual {before} → \
      {after}. The sentinel-hosted colour range is native in the \
      Lightroom sidecar.",
        " 已附加 {label}（局部曝光 {ev} EV、色彩增益 [{g0} {g1} {g2}]、饱和度 {sat}）：色带残差 {before} → {after}。由全画面 LINEAR 承载的颜色范围会原生写入 Lightroom 边车。"),
    (" Colour range on the {band} band abstained: {reason}.",
        " {band} 色带上的颜色范围已放弃：{reason}。"),
    (" Local-field ceiling: global {global}, ceiling {ceiling}, realized \
      {realized}, saturated vertices {saturated}, CG iterations {iterations}.",
        " 局部场上限：全局 {global}，上限 {ceiling}，已实现 {realized}，饱和顶点 {saturated}，CG 迭代 {iterations}。"),
    (" Local-field shape: R2 tiles {r2_tiles}, R2 linear {r2_linear}, verdict \
      {shape}, effective tile cap {cap}, structured bins [{structured}].",
        " 局部场形状：分块 R2 {r2_tiles}，线性 R2 {r2_linear}，判定 {shape}，有效分块上限 {cap}，结构化桶 [{structured}]。"),
    (" Local-field band skipped: bin {bin}, dispersion {dispersion}/255, \
      maximum {max}/255.",
        " 局部场亮度段已跳过：桶 {bin}，离散度 {dispersion}/255，上限 {max}/255。"),
    (" Local-field realized after {producer}: frame {err_after}, ceiling \
      {ceiling}, share {realized}.",
        " 局部场在 {producer} 后的实现量：全画面 {err_after}，上限 {ceiling}，比例 {realized}。"),
    (" Local-field stop after {producer}: the field re-read on this state \
      reaches {ceiling} from {global} (frame {err_after}), a gain under the margin \
      {margin}; skipped [{skipped}].",
        " 局部场在 {producer} 后停止：在当前状态重读的局部场从 {global} 最多到 {ceiling}（画面 {err_after}），增益不到余量 {margin}；跳过 [{skipped}]。"),
    (" Colour field attached ({x}x{y}x{b} vertices): frame {before} -> {after}, \
      ceiling {ceiling}, share {realized}, saturated vertices {saturated}. It is \
      rendered in-app only — classic XMP has no coordinate system for a smooth \
      local field, so the Lightroom sidecar carries the rest of this recipe \
      without it.",
        " 已附加颜色场（{x}x{y}x{b} 个顶点）：整幅 {before} -> {after}，上限 {ceiling}，占比 {realized}，饱和顶点 {saturated}。它只在本机引擎中渲染 —— 经典 XMP 无法描述平滑的局部色场，因此 Lightroom 边车文件会带上这份配方的其余部分，但不含它。"),
    (" No colour field was attached: the frame it renders, {with}, is not \
      more than {margin} better than the frame this fit already reached \
      ({err_after}), so there was nothing left for it to carry.",
        " 未附加颜色场：加上色场后的整幅误差 {with} 相比本次反推已经达到的整幅误差（{err_after}）并没有好过 {margin}，因此它没有还能承担的部分。"),
    (" No colour field was solved at the {stage} stage: the field solver found \
      no evidence to fit, so nothing was measured and nothing attached.",
        " 在 {stage} 阶段没有解出颜色场：色场求解器找不到可拟合的证据，因此什么都没有测量、也没有附加。"),
    (" Colour field cell admission: {admitted} of {read} measured cells took the \
      support-free solve, because the target's own cell means vouch there what \
      their pixels cannot, at a per-channel gain bound of {bound}. The rest kept \
      the support-weighted solve.",
        " 颜色场的单元准入：{read} 个已测量单元中有 {admitted} 个采用了不带结构支持项的求解，因为在那里目标自身的单元均值能担保其像素无法担保的部分，逐通道增益上限为 {bound}。其余单元保留带结构支持项的求解。"),
    (" Colour field layout admission: {read} cells the pixel-scale evidence could \
      not read, or weighs only a minority of, lie inside a region the segmenter \
      found in both frames and were read on that pairing instead, and {admitted} \
      took the support-free solve on the same cell-mean verdict the measured \
      cells take it on.",
        " 颜色场的布局准入：有 {read} 个像素级证据读不到、或只读到其中少数像素的单元位于分割器在两帧里都找到的同一区域内，改按该区域配对来读；其中 {admitted} 个按与已测单元相同的格均值裁定采用了不带结构支持项的求解。"),
    (" Colour field axis admission: of the cells that refused it whole, {whole} \
      took the support-free solve on the direction read along tone and along \
      colour separately, {colour} took its colour alone and {tone} its tone \
      alone, each landing closer to the target's own cell mean; only the others \
      kept the support-weighted solve.",
        " 颜色场的分轴准入：在整体拒绝该求解的单元中，有 {whole} 个按影调与颜色两个方向分别判读后采用了不带结构支持项的求解，{colour} 个只采用了它的颜色部分，{tone} 个只采用了它的影调部分，每一个都让本单元的均值更接近目标自身的单元均值；只有其余单元保留带结构支持项的求解。"),
    (" The solved colour field was given back: it improved the frame but moved \
      the {label} zone {before} -> {after}, a loss past the fit's own rounding, \
      and the field may not cost an attached zone that (per-zone do-no-harm check).",
        " 已解出的颜色场被退回：它让整幅画面更接近目标，但把 {label} 分区从 {before} 变成 {after}，超出了反推自身的取整误差，而颜色场不允许让已附加的分区变差这么多（逐分区不使画面变差的检查）。"),
    (" The solved colour field moved the {label} zone {before} -> {first}, a \
      loss the field may not cause an attached zone, so that zone was pinned to its own \
      render and the field solved again around it: with the field it ships the \
      zone reads {after}.",
        " 已解出的颜色场把 {label} 分区从 {before} 变成 {first}，而颜色场不允许让已附加的分区变差，于是把该分区固定在它自己的渲染上，避开它重新求解颜色场：带上最终交付的颜色场，该分区读数为 {after}。"),
    (" The solved colour field was given back: rendering it moved the frame \
      {before} -> {after}, away from the target rather than toward it \
      (do-no-harm check).",
        " 已解出的颜色场被退回：渲染它把整幅从 {before} 变成 {after}，离目标更远而不是更近（不使画面变差的检查）。"),
    (" Field mask {n} proposed: {sign} m={mass} s={share_src}/{share_tgt} D={d} p={pixels}.",
        " 自由形状场蒙版 {n} 已提出：符号 {sign}，质量 {mass}，证据占比为源图 {share_src}、目标图 {share_tgt}，D={d}，{pixels} 个像素。"),
    (" Field mask {n} attached: {err_before}->{err_after}, cross-boundary step \
      {step}, of which the target's own boundary asks {asked}; the unasked part \
      context-charged {charged} (bitmap/XMP loss).",
        " 自由形状场蒙版 {n} 已作为引擎位图附加：合成全画面 {err_before} -> {err_after}，跨边界跳变 {step}，其中目标自身边界要求 {asked}；未要求部分的语境计费读数 {charged}。经典 XMP 会以已命名的位图蒙版损失不包含此校正。"),
    (" Field mask component(s) {n} refused: {why}.",
        " 自由形状场蒙版分量 {n} 已拒绝：{why}。"),
    (" No tone move was solved for {label}: its own population covers \
      {knots} of the 8 tone knots, and a slider solve needs at least 2.",
        " 未为 {label} 求解色调移动：它自身的人口只覆盖 8 个色调节点中的 {knots} 个，而滑块求解至少需要 2 个。"),
    (" Field mask candidate {n} was not offered: an accepted spatial tile \
      already covers it ({filter}), p={pixels} s={share_src}/{share_tgt}.",
        " 自由形状场蒙版候选 {n} 未提出：已被接受的空间图块覆盖（{filter}），{pixels} 个像素，证据占比为源图 {share_src}、目标图 {share_tgt}。"),
    (" No field mask qualified: {why}.",
        " 没有符合条件的自由形状场蒙版：{why}。"),
    (" [revision round {round} failed ({e}) — keeping the previous verified proposal]",
        " [第 {round} 轮修订失败（{e}）——保留上一轮已验证的提案]"),
    (" [verification of revision round {round} failed ({e}) — keeping the previous \
      verified proposal]",
        " [第 {round} 轮修订的验证失败（{e}）——保留上一轮已验证的提案]"),
    (" [the verifier did not rate revision round {round} above the proposal it revised — \
      keeping that proposal]",
        " [验证器认为第 {round} 轮修订并不比上一轮的提案更好——保留上一轮的提案]"),
    (" [the verifier could not check this proposal ({e}) — it is kept unverified and is not \
      accepted automatically]",
        " [验证器无法检查这个提案（{e}）——保留但未经验证，不会自动接受]"),
    (" [this analysis looked at the camera's embedded preview because the RAW's neutral \
      develop could not be made ({e})]",
        " [这次分析看的是相机内嵌预览，因为无法生成 RAW 的中性显影（{e}）]"),
    // ── R23-1: the vision proposer's own HSL-length repair (openai.rs) ───────
    (" [the proposal's 8-band colour mixer arrived with the wrong number of values \
      ({axes}) — the missing bands were read as neutral 0 and any extra ones dropped, \
      so the rest of the proposal was kept]",
        " [提案的 8 段色彩混合器数值个数不对（{axes}）——少掉的色段按中性 0 读取，多出的已丢弃，提案其余部分保留]"),
    // ── R20 visual judge closed loop (pipeline.rs) ───────────────────────────
    (" [AI visual review: {score}/100 — {critique}]",
        " [AI 视觉复查：{score}/100——{critique}]"),
    (" [AI visual review: {score1}/100 first; a guided revision re-scored \
      {score2}/100 and was adopted — {critique}]",
        " [AI 视觉复查：首次 {score1}/100；按其提示修订后复查 {score2}/100，已采用——{critique}]"),
    (" [AI visual review: {score1}/100 — {critique}; the guided revision \
      re-scored lower ({score2}/100) and was discarded (do-no-harm)]",
        " [AI 视觉复查：{score1}/100——{critique}；提示修订后得分更低（{score2}/100），已弃用（do-no-harm）]"),
    (" [AI visual review: {score1}/100; shown the guided revision beside this \
      develop, the judge preferred this one and the revision was discarded \
      (do-no-harm) — {critique}]",
        " [AI 视觉复查：{score1}/100；把提示修订与这一版并排比较后，视觉模型更喜欢这一版，修订已弃用（do-no-harm）——{critique}]"),
    (" [AI visual review: {score}/100 — {critique}; the guided revision \
      returned the same recipe — keeping it]",
        " [AI 视觉复查：{score}/100——{critique}；提示修订返回了相同配方，已保留]"),
    (" [AI visual review: {score}/100 — {critique}; the guided revision \
      round failed ({e}) — keeping the reviewed develop]",
        " [AI 视觉复查：{score}/100——{critique}；提示修订轮失败（{e}）——保留已复查的提案]"),
    (" [AI visual review: {score}/100 — {critique}; the guided revision \
      could not be re-judged ({e}) and was discarded (do-no-harm)]",
        " [AI 视觉复查：{score}/100——{critique}；修订结果无法复查（{e}），已弃用（do-no-harm）]"),
    (" [AI visual review unavailable ({e}) — the develop was not visually \
      checked]",
        " [AI 视觉复查不可用（{e}）——本次显影未经视觉检查]"),
    // ── the AI edit (pipeline/edit.rs, pipeline/develop.rs) ─────────────────
    (" [AI edit: {look}]",
        " [AI 调整：{look}]"),
    (" [The AI edit followed {n} reference photograph(s) as direct guides: {files}]",
        " [AI 调整以 {n} 张参考照片为直接依据：{files}]"),
    (" [No sky mask for the AI edit ({e}) — the whole frame was measured as one area]",
        " [AI 调整时没有天空蒙版（{e}）——整幅画面按一个区域测量]"),
    (" [Edits the AI named that were not applied: {edits}]",
        " [AI 给出但没有采用的调整：{edits}]"),
    (" [A mask the AI edit added has no pixels yet ({e}) — it changes nothing until it is cut]",
        " [AI 调整新加的蒙版还没有选区（{e}）——在选区做好之前它不起作用]"),
    (" [The AI edit departs from the references' {area}: {why}]",
        " [AI 调整在{area}上没有按参考照片走：{why}]"),
    (" [Dose after measuring the result ({n} local renders): {doses}]",
        " [按结果测量后的力度（本机渲染 {n} 次）：{doses}]"),
    (" [Where the result stands: {reading}]",
        " [结果走到了哪里：{reading}]"),
    (" [Where the AI's controls fell short the engine added: {tools}]",
        " [AI 给的滑杆做不到的地方，本机补上了：{tools}]"),
    (" [Still short after the dose: {short}]",
        " [调完力度后还差：{short}]"),
    (" [Instruction check of the AI edit: {score}/100 — {critique}]",
        " [AI 调整是否按要求做到：{score}/100——{critique}]"),
    (" [Technical check of the AI edit: {defects}]",
        " [AI 调整的画质检查：{defects}]"),
    (" [Revision {round} of the AI edit, made with the check's findings: the check judged it better than the develop it revised ({score1}/100 → {score2}/100), and it was kept]",
        " [按检查的意见做的第 {round} 次修订：检查判定它比被修订的那一版更好（{score1}/100 → {score2}/100），已采用]"),
    (" [Revision {round} of the AI edit, made with the check's findings: the check did not judge it better than the develop it revised ({score1}/100 → {score2}/100) — that develop was kept]",
        " [按检查的意见做的第 {round} 次修订：检查没有判定它比被修订的那一版更好（{score1}/100 → {score2}/100）——保留那一版]"),
    (" [Revision {round} of the AI edit, made with the check's findings: the check did not judge it better than the develop it revised ({score1}/100 → {score2}/100) and named a technical defect in it ({defects}) — that develop was kept]",
        " [按检查的意见做的第 {round} 次修订：检查没有判定它比被修订的那一版更好（{score1}/100 → {score2}/100），并指出它的画质问题（{defects}）——保留那一版]"),
    (" [Revision {round} of the AI edit failed ({e}) — the best develop so far was kept]",
        " [AI 调整的第 {round} 次修订失败（{e}）——保留目前最好的一版]"),
    (" [The AI edit was not checked against the instruction — it is delivered as made]",
        " [AI 调整没有按要求检查——按做好的结果交付]"),
    (" [The AI edit failed ({e}) — the controls analysis ran instead]",
        " [AI 调整失败（{e}）——改为运行参数分析]"),
    (" [The AI edit cannot run here ({why}) — the controls analysis ran instead]",
        " [这里无法运行 AI 调整（{why}）——改为运行参数分析]"),
    // ── R23-4: one intermediate round of the multi-round convergence loop ───
    (" [AI visual review round {round}: {score1}/100 → a guided revision \
      re-scored {score2}/100 and was adopted; still under the {target}/100 \
      target, so another round was bought]",
        " [AI 视觉复查第 {round} 轮：{score1}/100 → 按提示修订后复查 {score2}/100，已采用；仍低于 {target}/100 的目标，因此继续下一轮]"),
    // ── R23-4: deep thinking — the three single-sentence fields ─────────────
    (" [deep thinking — what it saw: {scene}]",
        " [深度思考——它读到的画面：{scene}]"),
    (" [deep thinking — the look it aimed for: {look}]",
        " [深度思考——它想要的成片效果：{look}]"),
    (" [deep thinking — its own critique against your strength target: {critique}]",
        " [深度思考——它对照你的强度目标做的自查：{critique}]"),
    // The deep-thinking box (user feedback 2026-09-11): the same notes, drawn
    // OUT of the sentence with a lead-in of our own per row.
    ("Deep thinking · its working", "深度思考 · 推理过程"),
    ("View full text…", "查看全文…"),
    ("Minimize", "最小化"),
    ("Maximize", "最大化"),
    ("Restore", "还原"),
    ("Close", "关闭"),
    ("Flow", "流量"),
    ("Plug-ins", "插件"),
    (" Plug-ins set over the fitted develop: {modules} (difference {before} without them, {after} with them).",
        " 反推结果上用到的插件：{modules}（与目标的差距：不用时 {before}，用了 {after}）。"),
    (" The plug-ins switched on brought the result no closer to the target, so they were switched off here.",
        " 打开的插件没有让结果更接近目标，所以在这张结果上关掉了。"),
    ("Workshop modules", "工坊插件"),
    // The plug-ins that come with the app (`src/custom/shipped/*.json`).
    ("Soft glow", "柔和光晕"),
    ("Dreamy", "梦幻"),
    ("Neon night", "霓虹夜景"),
    ("Warm light", "暖光"),
    ("Cool light", "冷光"),
    ("Starburst", "星芒"),
    ("Highlight glow", "高光柔光"),
    ("Bright parts give off a soft glow or streaks. Two strips choose which brightness and which colours glow; it can be tinted, scattered, or painted onto one part.", "让亮处发出柔和的光或条纹。两条色带选哪些亮度、哪些颜色的光会发光；可染色、散射，也可只涂一块地方。"),
    ("Kind of light", "光的样子"),
    ("Soft", "漫射"),
    ("Streaks", "条纹"),
    ("Spread", "范围"),
    ("Brightness that glows", "发光的亮度"),
    ("Colours that glow", "发光的颜色"),
    ("Colour fringes", "光散射（彩色边）"),
    ("Number of streaks", "条纹数"),
    ("Streak detail", "条纹细节"),
    ("Tint colour", "染成的颜色"),
    ("Tint strength", "染色"),
    ("Only the glowing light", "只看发光的部分"),
    ("Light beams", "光束"),
    ("Light streams out of the bright parts from the place of the light; dark things in its way block it.", "让亮处的光从光源位置射出来，暗的物体会挡住光。"),
    ("Light, left (0) to right (1)", "光源左右位置（0 左 1 右）"),
    ("Light, top (0) to bottom (1)", "光源上下位置（0 上 1 下）"),
    ("Beam length", "光束长度"),
    ("Glows from this brightness", "从多亮开始发光"),
    ("Star streaks", "星芒光条"),
    ("The brightest points of light grow long thin rays; set their angle and length.", "让最亮的光点拉出细长的光芒，可调角度和长度。"),
    ("Ray length", "光芒长度"),
    ("Cross (0 one line, 1 both)", "十字光芒（0 单条 1 十字）"),
    ("On: the photo is drawn with this plug-in. Off: it is drawn without it, and the sliders keep their values.", "打开：照片带上这个插件的效果。关闭：去掉效果，滑杆的数值保留。"),
    ("One photo takes at most {n} plug-ins", "一张照片最多用 {n} 个插件"),
    ("Back to this plug-in's defaults", "这个插件的滑杆全部回到默认"),
    ("Show only what this plug-in works from", "只看这个插件取到的部分"),
    ("Presets", "预设"),
    ("None yet", "还没有"),
    ("Preset name", "预设名字"),
    ("Keep these sliders as a preset", "把现在的滑杆存成预设"),
    ("Delete this preset", "删除这个预设"),
    ("The preset change was not kept: {why}", "预设没存上：{why}"),
    ("The presets could not be read: {why}", "预设读不出来：{why}"),
    ("Paint where this plug-in works; with nothing painted it works on the whole photo", "涂出这个插件作用的地方；不涂就作用在整张照片"),
    ("Work everywhere except the painted area", "改成只作用在没涂的地方"),
    ("Drop the painted area: the plug-in works on the whole photo again", "清掉涂抹：插件重新作用在整张照片"),
    ("Take the colour from the photo: click a spot", "从照片上取颜色：点一下想要的颜色"),
    ("Colour eyedropper — click the colour the plug-in should take · Esc to exit", "取色——点一下要给插件用的颜色 · Esc 退出"),
    ("Drag an edge, or the middle to move it all; the marks above make each edge softer · double-click resets",
        "拖两边改范围，拖中间整体移动；上面的小标记越往外，边缘越柔和 · 双击恢复"),
    ("This photo has another version of the plug-in than the Workshop: take the Workshop's, and keep the sliders both have",
        "这张照片上的插件和工坊里的版本不一样：换成工坊里的，两边都有的滑杆数值保留"),
    ("🎯 Place on the photo", "🎯 在照片上点位置"),
    ("Click or drag on the photo to put this point there; the sliders above reach past its edges", "在照片上点一下或拖动，位置就放到那里；要放到照片外面，用上面的滑杆"),
    ("Point — click or drag on the photo to place it · Esc to exit", "定位置——在照片上点一下或拖动 · Esc 退出"),
    ("That spot is grey and has no hue — click a coloured one", "这里是灰的，没有色相——换个有颜色的地方点"),
    ("Lens Blur", "镜头虚化"),
    ("lens blur", "镜头虚化"),
    ("🤖 Estimate depth", "🤖 估算景深"),
    ("🤖 Re-estimate depth", "🤖 重新估算景深"),
    ("MoGe-2 estimates how far away every part of the photo is (Python helper; the first run downloads a ~1.3 GB model). Then click the photo to choose what stays sharp.",
     "MoGe-2 估算照片里每一处离镜头多远（Python 配套脚本；首次运行会下载约 1.3 GB 的模型）。之后在照片上点一下，选定哪里保持清晰。"),
    ("This feature needs AutoShade's Python helper, which this download does not include. Install the full package, or (advanced) set AUTOSHADE_DEPTH_SCRIPT to the path of depth.py",
     "此功能需要 AutoShade 的 Python 配套脚本，当前安装包未包含。请安装完整版，或（高级）把 AUTOSHADE_DEPTH_SCRIPT 设为 depth.py 的路径"),
    ("Estimate the depth first, then click the photo to choose what stays sharp.", "先估算景深，再在照片上点一下选定哪里保持清晰。"),
    ("Show/mute the lens blur without losing its settings", "显示/关闭镜头虚化，设置保留"),
    ("🎯 Pick focus", "🎯 点选对焦"),
    ("Click the photo: whatever is at that distance stays sharp; nearer and farther blur by how far they are from it.",
     "在照片上点一下：与该处同样远的东西保持清晰，更近或更远的按离它多远逐渐虚化。"),
    ("Remove the lens blur", "移除镜头虚化"),
    ("Blur amount", "虚化强度"),
    ("Focus range", "清晰范围"),
    ("Rendered here and in every export from this app; Lightroom's sidecar cannot carry it.",
     "在本应用里和每次导出中都会渲染；Lightroom 的 XMP 带不走它。"),
    ("AI estimating depth… (the first run downloads the model)", "AI 正在估算景深……（首次运行会下载模型）"),
    ("Depth estimate failed", "景深估算失败"),
    ("Depth estimated — click the photo to choose what stays sharp", "景深已估算——在照片上点一下，选定哪里保持清晰"),
    ("Depth re-estimated — the focus point and sliders are kept", "景深已重新估算——对焦点和滑块保持不变"),
    ("Focus set — the blur follows the distance of what you clicked", "已对焦——虚化按你点中位置的远近变化"),
    ("The lens blur was not pasted — its depth map was measured on the source photo (estimate the depth on each target)",
     "镜头虚化未粘贴——它的景深图是在源照片上估算的（请在每张目标照片上重新估算）"),
    ("3-way", "三色轮"),
    ("Drag: angle = hue, distance from the centre = saturation · Shift for fine control · double-click to reset",
     "拖动：角度 = 色相，离中心的距离 = 饱和度 · 按住 Shift 微调 · 双击复位"),
    ("How soft the brush edge is: 0 = a hard edge, 100 = fading from the centre. The inner ring on the image marks where the fade starts.",
     "笔刷边缘有多软：0 = 硬边，100 = 从中心就开始变淡。画面上的内圈标出开始变淡的位置。"),
    ("How much one pass lays down: 100 = full strength at once; lower builds up gradually as you paint over the same place.",
     "每涂一遍下多少：100 = 一次到位；调低后在同一处反复涂才逐渐加深。"),
    ("AI analysis · full text", "AI 分析 · 全文"),
    ("What it saw:", "它读到的画面："),
    ("The look it aimed for:", "它想要的成片效果："),
    ("Its own critique against your strength target:", "它对照你的强度目标做的自查："),
    ("Pixel tools it suggests (nothing was run):", "它建议的像素工具（未运行任何一项）："),
    // ── R23-1b: the pixel-tool suggestions (advice only, nothing was run) ────
    (" [it also suggests the pixel tools (nothing was run — these are for you to \
      choose): {tools}]",
        " [它还建议用这些像素工具（未运行任何操作——是否使用由你决定）：{tools}]"),
    ("\n⚠ the response did not preserve mask identities (a mask was renamed or \
      duplicated) — your masks were kept unchanged and the model's mask edits were \
      discarded",
        "\n⚠ 响应未保留蒙版身份（有蒙版被改名或复制）——你的蒙版保持原样，模型的蒙版编辑已丢弃"),
    ("AI vision was unavailable ({e}), so a simple automatic exposure fix was applied instead: mean luma {mean}/255, clipped black/white {clip_b}%/{clip_w}% → exposure {ev}EV, highlights {hl}, shadows {sh}. Check the Analysis model settings.",
        "AI 视觉不可用（{e}），已改用基本的自动曝光修正：平均亮度 {mean}/255，黑/白裁剪 {clip_b}%/{clip_w}% → 曝光 {ev}EV、高光 {hl}、阴影 {sh}。请检查设置中的分析模型。"),
    ("No AI vision (the analysis model is not set up), so a simple automatic exposure fix was applied instead: mean luma {mean}/255, clipped black/white {clip_b}%/{clip_w}% → exposure {ev}EV, highlights {hl}, shadows {sh}. Set up the Analysis model in Settings.",
        "没有 AI 视觉（分析模型未设置），已改用基本的自动曝光修正：平均亮度 {mean}/255，黑/白裁剪 {clip_b}%/{clip_w}% → 曝光 {ev}EV、高光 {hl}、阴影 {sh}。请在设置里配置分析模型。"),
    ("AI spot-detection failed ({e}); healed the painted mask only.",
        "AI 斑点检测失败（{e}）；仅修复了手绘蒙版。"),
    ("; ", "；"),
    ("{n} of {planned} spot(s) left untouched — no donor area of the spot's own size fits inside the frame around it",
        "{n}/{planned} 处未修复 — 画面内容不下与瑕疵同等大小的取样区域"),
    ("healed {n} of {total} painted region(s) — the rest exceeded the retouch budget \
      ({max_spots} regions / {max_bbox}x bbox / {max_disk}x \
      heal coverage) and were left UNTOUCHED; paint fewer or smaller regions",
        "已修复 {n}/{total} 个手绘区域——其余超出修饰预算（{max_spots} 区 / {max_bbox}x 包围盒 / {max_disk}x 修复覆盖），保持未动；请少画或画小一些"),

    // ── Round-12 L12#3: tofu disclosure for uncovered writing scripts ────────
    ("some file names use characters no installed font can draw ({sample}) — they show as boxes",
        "部分文件名使用了已安装字体无法绘制的字符（{sample}）——它们会显示为方块"),

    // ── Round-12 阶段4: export format + depth (ExportFormat::label) ──────────
    // "16-bit TIFF" already exists above; "JPEG" is allow-listed jargon.
    ("8-bit TIFF", "8 位 TIFF"),
    ("16-bit PNG", "16 位 PNG"),
    ("8-bit PNG", "8 位 PNG"),
    // Identical on purpose: format jargon (also in the bypass allow-list),
    // but the label() extractor demands the pair exist.
    ("JPEG", "JPEG"),

    // ── Round-13 easter eggs (user request: 讽刺 Adobe 的拉跨技术和昂贵定价) ──
    ("skymanbp's AS — the “As” stands for AutoShade, not an Adobe subscription. Rent paid to date: $0.00.",
        "skymanbp's AS——「As」是 AutoShade，不是 Adobe 订阅。迄今已缴月租：$0.00。"),
    // ── v1.18.5: the update check (Settings → About; update_check.rs) ──
    ("Updates", "更新"),
    ("Not checked yet.", "尚未检查。"),
    ("Checking…", "正在检查…"),
    ("You have the latest version ({version}).", "已是最新版本（{version}）。"),
    ("Version {version} is available.", "有新版本：{version}。"),
    ("Could not check: no connection.", "无法检查：没有网络连接。"),
    ("Could not check: GitHub refused the request.", "无法检查：GitHub 拒绝了请求。"),
    ("Could not check: GitHub's answer could not be read.", "无法检查：GitHub 的回复无法读取。"),
    ("Check now", "立即检查"),
    ("Open the download page", "打开下载页面"),
    ("Skip this version", "跳过此版本"),
    ("You chose to skip this version: the automatic check will not mention it again.",
        "你已跳过此版本：自动检查不会再提起它。"),
    ("Check for updates automatically", "自动检查更新"),
    ("At most once a day, AutoShade asks GitHub which version is the latest. The request carries the program's name and version and nothing else; nothing is downloaded or installed.",
        "AutoShade 每天最多向 GitHub 查询一次最新版本号。请求里只有程序名和版本号，别的什么都不带；不会下载或安装任何东西。"),
    ("Turned off by the AUTOSHADE_NO_UPDATE_CHECK environment variable.",
        "已被环境变量 AUTOSHADE_NO_UPDATE_CHECK 关闭。"),
    ("AutoShade {version} is available — see Settings → About.",
        "AutoShade {version} 已发布——见「设置 → 关于」。"),
    ("Fun fact: this empty state finished loading while Photoshop's splash screen would still be painting its clouds.",
        "冷知识：这个空页面加载完的时候，Photoshop 的启动画面还没画完那朵云。"),
    ("Every shortcut above ships free — no Creative tier, no Cloud, no monthly ransom.",
        "以上快捷键全部免费——没有 Creative 档位，没有 Cloud，没有每月赎金。"),
    // ── R22 #4/#14b: AI panel (analysis / whole-image / reverse-fit) ──────────
    //    + the develop panel's group captions
    (" Boundary-continuity gate kept {n} zoned correction(s): introduced transition \
      rim {before} to {after} luma after shared differential shrink k={k}, of which \
      the target's own boundary asks {asked}; the unasked part context-charged \
      {charged}, colour {colour} charged {colour_charged} \
      (ceiling {max}, {transitions} measured transitions).",
        " 分区边界连续性门保留了 {n} 个分区校正：共享差异收缩 k={k} 后，引入的过渡边缘亮度由 {before} 变为 {after}，其中目标自身边界要求 {asked}；未要求部分的语境计费读数 {charged}，色彩读数 {colour}、计费后 {colour_charged}（上限 {max}，测量了 {transitions} 个过渡）。"),
    (" Zoned corrections dropped by the boundary-continuity gate: candidate \
      rim {before} luma, and even shared shrink k=0 left {after} \
      (context-charged {charged}, colour {colour} charged {colour_charged}, \
      ceiling {max}, {transitions} measured transitions).",
        " 分区校正被边界连续性门弃用：候选边缘亮度为 {before}，且共享收缩 k=0 时仍为 {after}（语境计费读数 {charged}，色彩读数 {colour}、计费后 {colour_charged}，上限 {max}，测量了 {transitions} 个过渡）。"),
    // v1.2.2 shipped these four English sentences with no zh entry, so the
    // GUI fell back to English mid-paragraph for a Chinese reader. The
    // "kept" line above is the same note whose wording moved from "signed"
    // to "introduced" in that batch, which orphaned its old translation.
    (" Zoned {n} correction(s) dropped by the boundary-continuity gate: \
      candidate introduced rim {before} luma, and the largest shrink inside \
      ceiling {max} was k={k}, whose render is byte-identical to the frame \
      without it — reading {after} luma (context-charged {charged}, colour \
      {colour} charged {colour_charged}) over {transitions} measured \
      transitions. An inert attachment would occupy the correction budget \
      and disclose a change it did not make.",
        " {n} 个分区校正被边界连续性门弃用：候选引入的边缘亮度为 {before}，而上限 {max} 之内最大的收缩为 k={k}，其渲染结果与不含该校正的画面逐字节相同——亮度读数为 {after}（语境计费读数 {charged}，色彩读数 {colour}、计费后 {colour_charged}），测量了 {transitions} 个过渡。无效的附加会占用校正预算，并报告一项它其实没有做出的改动。"),
    (" {label} correction refused after its boundary shrink to k={k}: at that \
     strength its own residual reads {after} against {before} for the same render \
     without it, with the frame {frame_before} -> {frame_after}; a shrunk \
     correction ships only while it still earns {quant} on its own pixels and the \
     frame guard holds (the frame may rise at most {quant}).",
     " {label} 校正在边界收缩到 k={k} 之后被拒绝：按该强度，其自身残差为 {after}，同一画面去掉它时为 {before}，画面 {frame_before} -> {frame_after}；收缩后的校正只有在自身像素上仍能赚到 {quant}、且画面最多变差 {quant} 时才会发出。"),
    (" No zoned {label} correction attached: every control that survived \
      the evidence and quality gates solved to neutral, so the zone \
      residual {before} is left uncorrected.",
        " 未附加 {label} 分区校正：通过证据门与质量门的每一项控制都解算为中性，因此 {before} 的分区残差保持未校正。"),
    (" The residual above was measured on this camera's embedded rendition, \
      which is the frame the fit and the review both saw. The delivered \
      render additionally applies this photo's own calibration ({what}), so \
      it is a different frame — closer to the target in luma, and differing \
      in chroma, because the camera curve is matched on luma alone.",
        " 上述残差是在本相机的嵌入渲染上测得的，那正是拟合与复查共同依据的画面。交付渲染还会额外应用这张照片自己的校准（{what}），因此那是另一幅画面——在亮度上更接近目标，在色度上则有所不同，因为相机曲线只按亮度匹配。"),
    (" Target geometry: lens-corrected (alignment {corrected} corrected vs {as_shot} as shot); the target was paired as it stands, in the lens-corrected frame the fit's source and masks are in.",
        " 目标几何：已做镜头校正（对齐读数：校正后 {corrected}，按拍摄 {as_shot}）；目标按原样配对，拟合源与蒙版都在这个镜头校正后的画幅里。"),
    (" Target geometry: as shot (alignment {corrected} corrected vs {as_shot} as shot); the target was paired as it stands and the lens profile's distortion and chromatic-aberration corrections were switched off, so the render keeps the geometry the target was exported with.",
        " 目标几何：按拍摄（对齐读数：校正后 {corrected}，按拍摄 {as_shot}）；目标按原样配对，镜头档的畸变与色差校正已关闭，渲染保持目标导出时的几何。"),
    (" Read again as the export renders it (full size, then resampled): {full} against {preview} on the fit's preview and {base} for the calibration-only base.",
        " 按导出的方式重读一遍（全尺寸渲染后再缩放）：{full}，拟合预览上是 {preview}，只做标定的基础配方是 {base}。"),
    (" Read as the export renders it, these controls did not earn their price against their own absence and were set back to zero: {controls}.",
        " 按导出的方式重读，这些控件和各自不出手时相比没有赚回自己的成本，已归零：{controls}。"),
    (" Read again as the export renders it (full size, then resampled), the finished recipe ({full}) did not come closer than the calibration-only base ({base}) by the objective's own rounding, so the base ships.",
        " 按导出的方式重读一遍（全尺寸渲染后再缩放），成片配方（{full}）没有比只做标定的基础配方（{base}）更接近目标，差距在目标函数自身的舍入以内，所以交付基础配方。"),
    (" Target geometry: undecided (alignment {corrected} corrected vs {as_shot} as shot, no clear margin); the lens profile was left as it was, and the target was paired as it stands with the source in the frame that profile renders.",
        " 目标几何：判不出（对齐读数：校正后 {corrected}，按拍摄 {as_shot}，差距不明显）；镜头档照旧，目标按原样配对，源图放进这份镜头档出图的画面里。"),
    ("Analysis", "分析"),
    ("Pixel-level AI tools stay at their tools: select subject / select sky in Local Masks, denoise in Detail, heal and fill in Retouch.",
        "像素级 AI 工具就近放置：选主体 / 选天空在局部蒙版，降噪在细节，修复填充在修饰。"),
    ("More AI features are in the AI area at the top of this panel",
        "更多 AI 功能都在本面板上方的 AI 区"),
    ("AI generation & reverse-fit", "AI 生图与反推"),
    ("AI analysis & auto develop", "AI 分析与自动调色"),
    ("Adjust the selected variant", "基于选中变体 AI 调整"),
    ("Type what to change on the selected card; the AI changes the card's controls toward it and keeps everything else as it is.",
        "写下要对选中变体改什么；AI 按它修改这张变体的控件，其余的保持不变。"),
    ("e.g. darken the sky a little, warm the faces, more texture on the rocks",
        "例如：天空压暗一点、人物暖一些、地面纹理再多些"),
    ("🤖 AI adjust", "🤖 AI 调整"),
    ("Adjust the SELECTED card's develop as you ask: the analysis model sees the card as it looks now with its controls and changes those controls toward your request - sliders, colour tools, curves, and masks for a part of the picture - keeping every other control as it is; this computer measures the result and scales the edits until they get there, and the result is checked against the request and, while it falls short, revised up to {rounds} times from the best result so far. The card's crop, lens corrections, your own masks and a reverse fit's work are kept. Written into the sliders - undoable. COST: at most {n} analysis-model calls with images. Enabled once the request box has text.",
        "按你的要求调整选中变体的显影：分析模型看到它现在的模样和它的控件，按你的要求修改这些控件——滑杆、色彩工具、曲线，以及只作用于画面某一部分的蒙版——其余控件保持不变；本机测量结果，把改动加大或减小到位，然后按要求检查结果，做得不够时从目前最好的结果出发修订，最多 {rounds} 次。它的裁切、镜头校正、你自己的蒙版和反推做出的部分都会保留。写进滑杆，可撤销。费用：最多 {n} 次带图的分析模型调用。请求框里有文字后才能点。"),
    ("Tone & Colour", "影调与色彩"),
    ("Detail & Lens", "细节与镜头"),
    ("Local & Pixel", "局部与像素"),
    ("Versions & Export", "版本与导出"),

    // ── Reimagine · generation-side fidelity reading (step 6) ────────────────
    ("auto-retry once if the result diverges", "结果结构偏离时自动重试一次"),
    ("After generating, the structural divergence D vs the original is measured. \
     If D ≥ {limit} (the reverse-fit's atmosphere threshold), buy ONE more \
     generation — a second paid image — and keep the closer result. \
     Off = never spend extra.",
        "生成后会测量结果与原图的结构差异 D。若 D ≥ {limit}（反推的氛围模式阈值），\
         则再买一张——第二次付费生成——并保留更贴合的一张。关闭 = 绝不额外花钱。"),
    (" · ⚠ structure diverged from the original (D={d} ≥ {limit}) — a reverse-fit will fall back to atmosphere mode",
        " · ⚠ 结构偏离原图（D={d} ≥ {limit}）——反推将退回氛围模式"),
    (" · faithful to the frame (structural divergence D={d})",
        " · 贴合原图（结构差异 D={d}）"),
    (" · the opt-in retry kept the closer of two results (discarded D={d0})",
        " · 自选重试保留了两张中更贴合的一张（弃用 D={d0}）"),

    // ── Reverse-fit · cross-image correspondence (step 7b) ──────────────────
    (" Spatial tile {id} eligible in derivation {generation}: frozen evidence \
      shares source {s}, target {t}, original D={d}, signed residual {residual} \
      (95% CI +/-{ci}, parent {parent}).",
        " 空间图块 {id} 在第 {generation} 次推导中符合条件：冻结证据占比为源图 {s}、目标图 {t}，原始 D={d}，有符号残差 {residual}（95% 置信区间 +/-{ci}，上一层 {parent}）。"),
    (" Spatial tile {id} attached: local residual \
      {before} -> {after}, composed frame {frame_before} -> {frame_after}, \
      boundary {boundary}.",
        " 空间图块 {id} 已附加：局部残差 {before} -> {after}，合成画面 {frame_before} -> {frame_after}，边界 {boundary}。"),
    (" Spatial tile {id} abstained in derivation {generation} ({reason}): \
      frozen evidence shares source \
      {s}, target {t}, original D={d}, signed residual {residual} (95% CI \
      +/-{ci}, parent {parent}).",
        " 空间图块 {id} 在第 {generation} 次推导中放弃（{reason}）：冻结证据占比为源图 {s}、目标图 {t}，原始 D={d}，有符号残差 {residual}（95% 置信区间 +/-{ci}，上一层 {parent}）。"),
    (" Spatial sweep {generation}: eligible parent nodes {eligible}; \
      abstentions by source share {s}, target share {t}, structural \
      divergence {d}, confidence interval {ci}, parent proximity {parent}, \
      other {other}.",
        " 空间扫描第 {generation} 代：符合条件的父节点 {eligible}；放弃——源占比 {s}、目标占比 {t}、结构分歧 {d}、置信区间 {ci}、贴近上层 {parent}、其他 {other}。"),
    (" Spatial traversal stopped at depth {depth} with a {cap}-tile attachment \
      cap; {attached} tile(s) attached.",
        " 空间推导在深度 {depth} 停止，附加上限为 {cap} 个图块；实际附加 {attached} 个。"),
    (" Spatial tile {id} passed the boundary gate: cross-boundary step \
      {before} -> {after} luma after direction-preserving shrink k={k}, of which \
      the target's own boundary asks {asked}; the unasked part context-charged \
      {charged}, colour {colour} charged {colour_charged} \
      (ceiling {max}, {transitions} measured crossings).",
        " 空间图块 {id} 通过边界门控：保持方向缩减 k={k} 后，跨边界跳变由 {before} -> {after} 亮度，其中目标自身边界要求 {asked}；未要求部分的语境计费读数 {charged}，色彩读数 {colour}、计费后 {colour_charged}（上限 {max}，测得 {transitions} 处穿越）。"),
    (" Spatial tile {id} refused by its boundary/composed-frame gate: \
      candidate step {before}, final reading {after}, context-charged \
      {charged}, colour {colour} charged {colour_charged}, ceiling {max} \
      ({transitions} measured crossings, k={k}).",
        " 空间图块 {id} 被边界/合成画面门控拒绝：候选跳变 {before}，最终读数 {after}，语境计费读数 {charged}，色彩读数 {colour}、计费后 {colour_charged}，上限 {max}（测得 {transitions} 处穿越，k={k}）。"),
    (" Guided mask refinement kept for {label}: coverage delta {coverage}, \
      guide-edge alignment {before} -> {after}, core pixels changed {core}.",
        " {label} 的引导蒙版细化已保留：覆盖变化 {coverage}，引导边缘对齐 {before} -> {after}，内部像素变化 {core}。"),
    (" Guided mask refinement abstained for {label}: coverage delta {coverage}, \
      guide-edge alignment {before} -> {after}, core pixels changed {core}; \
      the original mask bytes were retained.",
        " {label} 的引导蒙版细化已放弃：覆盖变化 {coverage}，引导边缘对齐 {before} -> {after}，内部像素变化 {core}；保留原始蒙版字节。"),
    (" Semantic mask feather widened for {label}: {share}% of the 50% \
      contour runs through guide detail too smooth to hide a seam, so the \
      alpha ramp there was broadened to a radius of up to {radius} px \
      (coverage delta {coverage}); where the guide has edges the alpha was \
      left untouched, so silhouettes stay crisp.",
        " {label} 的语义蒙版羽化已加宽：50% 等值线有 {share}% 落在平滑到藏不住接缝的引导图内容上，该处的 alpha 斜坡被展宽到最大 {radius} px 半径（覆盖变化 {coverage}）；引导图有边缘的地方 alpha 原样保留，因此轮廓依旧锐利。"),
    (" Semantic mask edge keyed to the scene for {label}: {share}% of the 50% \
      contour runs along an edge the scene itself makes, so within {radius} \
      px of it each pixel the model was unsure of was set to the share of it \
      that is this region's content, read off the scene's brightness between \
      the two sides (coverage delta {coverage}); where the scene is smooth \
      the ramp was left to the feather widening.",
        " {label} 的语义蒙版边缘已按画面定位：50% 等值线有 {share}% 沿着画面自身的边缘，那里 {radius} px 以内模型没把握的像素，按画面亮度在两侧之间的位置设为它属于该区域的比例（覆盖变化 {coverage}）；画面平滑的地方斜坡交给羽化加宽处理。"),
    (" Semantic mask edge keying abstained for {label}: {share}% of the 50% \
      contour runs along an edge the scene makes (coverage delta \
      {coverage}); the original mask bytes were retained.",
        " {label} 的语义蒙版边缘定位已放弃：50% 等值线有 {share}% 沿着画面自身的边缘（覆盖变化 {coverage}）；保留原始蒙版字节。"),
    (" Semantic mask confidence holes filled for {label}: {share}% of the \
      pixels the model left partial had no other region within {radius} px, \
      so they were not a transition between two regions but the model's \
      hesitation inside one; they were taken to that region's own level, \
      fully beyond twice that reach and fading to untouched at it.",
        " {label} 的语义蒙版置信空洞已填补：模型留下的半透明像素中有 {share}% 在 {radius} px 内没有别的区域，它们不是两个区域之间的过渡，而是模型在同一区域内部的犹豫；已补到所在区域的水平，超出两倍距离时完全补齐，在该距离处减为不动。"),
    (" Semantic mask feather widening abstained for {label}: {share}% of \
      the 50% contour was smooth enough to widen against a radius cap of \
      {radius} px (coverage delta {coverage}); the original mask bytes were \
      retained.",
        " {label} 的语义蒙版羽化加宽已放弃：50% 等值线只有 {share}% 平滑到可加宽，半径上限为 {radius} px（覆盖变化 {coverage}）；保留原始蒙版字节。"),
    (" · includes {n} spatial tile correction(s) (editable in the base layer's mask panel; native tiles export to XMP, retained rasters have a named loss)",
        " · 包含 {n} 个空间图块校正（可在底层的蒙版面板调整；原生图块写入 XMP，保留的位图有具名损失）"),
    (" · guided mask refinement: {kept} kept, {abstained} abstained",
        " · 引导蒙版细化：保留 {kept} 个，放弃 {abstained} 个"),

    (" Atmosphere white balance and exposure were solved from WHOLE-FRAME per-channel \
      weighted medians of both sides. That pairs the two frames as distributions, which \
      assumes both describe the same content — the assumption this mode is selected \
      precisely because it does not hold.",
        " 氛围模式的白平衡与曝光解自两侧的整帧逐通道加权中位数。这是把两张画面当作分布来配对，\
         其前提是两侧描述同一批内容——而正是因为该前提不成立，才选用了这个模式。"),
    (" Of that reference population, {share}% of the target has no confident counterpart \
      in the source (cross-image correspondence below {tau}, read on the sidecar's {grid} \
      cell grid, so this is a coarse share) — and defined those two controls all the same.",
        " 在该参照人口中，目标画面有 {share}% 在源图中没有可信对应（跨图对应低于 {tau}，\
         读自侧车的 {grid} 网格，故为粗粒度占比）——它们同样参与了上面两项控件的定义。"),
    (" Of the whole-frame reference population, {share}% of the target has no confident \
      counterpart in the source (cross-image correspondence below {tau}, read on the \
      sidecar's {grid} cell grid, so this is a coarse share) — and was EXCLUDED from \
      those two controls rather than left to define them.",
        " 在整帧参照人口中，目标画面有 {share}% 在源图中没有可信对应（跨图对应低于 {tau}，\
         读自侧车的 {grid} 网格，故为粗粒度占比）——这部分已被排除在上面两项控件之外，\
         而不是任其参与定义。"),
    (" Atmosphere white balance and exposure were solved from the SHARED-CONTENT \
      population of the two frames rather than from the whole frame: target pixels no \
      confident source pixel answers for are generated content that is not a rendition \
      of this frame, and source pixels whose content the target replaced have nothing \
      left to be compared with (cross-image correspondence below {tau} on either side), \
      so both were dropped before the per-channel weighted medians were read. That left \
      {src}% of the source's evidence mass and {tgt}% of the target's, and the two \
      distributions being paired now describe the same content. The fit's look error and \
      its validity cells were read on that same population against the corresponded \
      target, so the invented content neither asked for a move nor scored one.",
        " 氛围模式的白平衡与曝光解自两帧的「共有内容」人口，而非整帧：目标中没有任何可信源\
         像素为之作答的像素是生成内容，并非本帧的一种呈现；源中被目标替换掉的像素则已无物\
         可比（任一侧跨图对应低于 {tau}）——两者都在读取逐通道加权中位数之前被剔除。余下源\
         证据质量的 {src}% 与目标证据质量的 {tgt}%，被配对的这两个分布现在描述的是同一批\
         内容。拟合的外观误差与有效性格子也在这同一批人口上、对着对应后的目标读取，所以被\
         发明的内容既不提要求也不计分。"),
    (" The shared-content population that would have replaced it retains only {src}% of \
      the source's evidence mass and {tgt}% of the target's, under the {floor}% a \
      population must keep to be read as one — so the whole-frame medians above stand, \
      and so does their pairing assumption.",
        " 本可取而代之的共有内容人口只保留了源证据质量的 {src}% 与目标证据质量的 {tgt}%，\
         低于一个人口要被当作人口来读所需的 {floor}%——因此上面的整帧中位数继续成立，\
         其配对假设亦然。"),
    (" How much of that reference population has no counterpart in the source was not \
      measured: no cross-image correspondence field was available for this pair.",
        " 该参照人口中有多少在源图中没有对应，本次未测量：这一对没有可用的跨图对应场。"),
    (" Zoned {label} correction kept on its own pixels: they read {own_before} → \
      {own_after}, a gain of at least FIT_QUANT {quant}, and the frame {frame_before} → \
      {frame_after} (a guard: it may rise at most {quant}).",
        " {label} 区校正按本区像素保留：本区像素 {own_before} → {own_after}，增益至少达到 FIT_QUANT {quant}；全画面 {frame_before} → {frame_after}（全画面最多变差 {quant}）。"),
    (" Cross-image correspondence measured (DIFT): {cov}% of the frame has a confident counterpart in the target (median confidence {med}); full zone fits weight pairs by it and read shifted content at its corresponded position.",
        " 跨图对应已测量（DIFT）：画面 {cov}% 在目标中有可信对应（中位置信 {med}）；完整区拟合按其为像素对加权，并在对应位置读取被移动的内容。"),
    (" Cross-image correspondence unavailable ({e}) — the content-divergent estimators ran without it.",
        " 跨图对应不可用（{e}）——内容分歧估计器已在没有它的情况下运行。"),
    ("Adherence", "遵循度"),
    ("a system font was found but not loaded — {font}. File names in the scripts it covers may show as boxes.",
        // Deliberately says "字体" and not "系统字体": 系 (U+7CFB) is in no
        // other translated string, so embedding it would mean regenerating
        // all five font subsets for one glyph. The path in {font} says which
        // font it is far better than the adjective would.
        "字体已找到但未加载——{font}。用到这类文字的文件名可能显示为方块。"),
    ("decoding", "解码"),
    // ── library OR direction (user ruling 2026-10-14) ───────────────────────
    ("Guided by", "依据"),
    ("Reference library", "参考图库"),
    ("The AI follows the finished photos in your reference library closest to this one; the Direction text is not sent.",
        "AI 跟随参考图库里与这张最接近的成片；「方向」文本不会发送。"),
    ("The AI follows the Direction you type; the reference library is not read.",
        "AI 按你写的「方向」调色；不读取参考图库。"),
    ("Guided by the Direction: the analysis reads no library",
        "依据「方向」：本次分析不读取图库"),
    ("How far AI proposals follow the looks in your reference library: below 85% they stay within its grading, from 85% they reproduce its look (0 = ignore it). Greyed while the Direction guides.",
        "AI 提案跟随参考图库里外观的程度：低于 85% 时不超出参考的调色力度，85% 起照着参考的外观来调（0 = 不参考）。依据「方向」时不可用。"),
    ("How closely the AI follows your direction; disabled until the Direction guides and has text. At 40% or below it is a Hint; from 40% to 70% it is followed (Direct); above 70% it is a firm Brief. It changes only what the AI is asked, never a slider limit.",
        "AI 对你所写方向的遵循程度；只有依据「方向」且已写了文本时可用。不高于 40% 当作提示（Hint）；40-70% 照着做（Direct）；高于 70% 当作硬性要求（Brief）。只改变对 AI 的要求，不改变任何滑杆上限。"),
    ("A local model (Qwen3-VL-2B, 4.3 GB, downloaded once; builds get slower) writes a few phrases per photo about its GRADE — \"warm, faded, low contrast\" — which go to the AI beside each reference. Nothing leaves this machine and nothing is billed. Off = the references go without words.",
        "本地模型（Qwen3-VL-2B，4.3 GB，只下载一次；建库会变慢）为每张照片写几个描述其调色的短语——如「偏暖、褪色、低反差」——随每张参考一起发给 AI。数据不离开本机，也不计费。关闭 = 参考不带文字说明。"),
    ("Each analysis measures this photo with a local model (SigLIP 2, 1.5 GB, downloaded once) and picks the closest references. Building a library turns this on, since the build has already downloaded the model.",
        "每次分析都会用本地模型（SigLIP 2，1.5 GB，只下载一次）测量这张照片，挑出最接近的参考。建库会自动打开这个开关，因为建库时模型已经下载好了。"),
    // ── the reference library (2026-10-13 redesign) ─────────────────────────
    (" [a reference photo could not be prepared ({e}) — it went as words only]",
        " [有一张参考照片没能准备好（{e}）——它只以文字发送]"),
    (" [no reference look was available for this photo — the Style slider ({pct}%) had no effect on this develop. Build your reference library in the AI panel → Reference library: a folder of finished photos whose look you like]",
        " [这张照片没有可用的参考外观——本次显影中风格滑杆（{pct}%）未起作用。请在 AI 面板 → 参考图库 中建库：选一个装着你喜欢的成片的文件夹]"),
    (" [no finished photo in your reference library is close enough to this photo in both scene and light — this develop went without references, so the Style slider ({pct}%) had no effect]",
        " [你的参考图库里没有哪张成片在场景和光线上都与这张足够接近——本次显影没有用参考，风格滑杆（{pct}%）未起作用]"),
    (" [reference library unavailable ({e}) — the Style slider had no effect on this develop]",
        " [参考图库不可用（{e}）——本次显影中风格滑杆未起作用]"),
    (" [reference looks: {files} — the {n} closest finished photos in your reference library]",
        " [参考外观：{files}——你的参考图库里最接近的 {n} 张成片]"),
    (" [{n} reference photo(s) also went to the vision model as images — that many extra images on each call of this analysis]",
        " [另有 {n} 张参考照片作为图片发给了视觉模型——本次分析的每次调用都会多出这么多张图片]"),
    ("Also show the model the reference photos",
        "同时把参考照片发给模型"),
    ("Write look phrases (local model)",
        "写外观短语（本地模型）"),
    ("Build a reference library first — there is no reference photo to send",
        "请先建好参考图库——现在没有参考照片可发"),
    ("Building the reference library failed: {err}",
        "建参考图库失败：{err}"),
    ("Building the reference library from {path} … the first build measures every photo, so a big folder takes minutes",
        "正在从 {path} 建参考图库……首次建库要逐张测量，文件夹大时需要几分钟"),
    ("Choose a folder of finished photos whose look you like — your own exports or anyone's. Nothing reads their .xmp: each photo is measured from its pixels. Building starts as soon as you choose.",
        "选一个装着你喜欢的成片的文件夹——你自己导出的或别人的都行。不读取任何 .xmp：每张照片都从像素测量。选好后立即开始建库。"),
    ("How bold the AI's edit is — a different axis from Style, which asks how closely it copies your references. From 41% up the AI must decide each colour control explicitly; the default 65% (double-click to reset) leans a little bolder. Above 70% it is told to use its controls at a strength a viewer can see, and the visual review may run up to 3 rounds — the same ceiling 「Deep thinking」 raises it to; either one alone makes the worst case 17 API calls (10 carrying images). The clipping and white-point safeguards never loosen.",
        "AI 下手多重 —— 与「风格」是两条轴：风格管的是多像你的参考。41% 起，AI 要对每个颜色控件逐一表态；默认 65%（双击复位）比中间再进一点。高于 70% 时要求它把想用的控件用到看得见的力度，视觉复查最多 3 轮 —— 与勾选「深度思考」相同的上限；两者占其一，最多 17 次 API 调用（其中 10 次带图）。高光与黑位的安全边界不会放宽。"),
    ("Measure every finished photo in that folder (local compute, no API cost). A rebuild measures only new or changed photos. It cannot be cancelled, and a failed build leaves your existing library untouched.",
        "逐张测量该文件夹里的成片（本地计算，不产生 API 费用）。重建时只测量新增或改过的照片。建库不能取消；建库失败时原有图库保持不变。"),
    ("No reference library yet — the Style slider above has nothing to follow. Pick a folder of finished photos whose look you like (JPEG, TIFF or PNG exports).",
        "还没有参考图库——上面的风格滑杆没有可跟随的对象。请选一个装着你喜欢的成片的文件夹（JPEG、TIFF 或 PNG 导出图）。"),
    ("Reference library built: {n} finished photos from {path}",
        "参考图库已建好：来自 {path} 的 {n} 张成片"),
    ("Reference library built: {n} finished photos from {path}, {m} with look phrases",
        "参考图库已建好：来自 {path} 的 {n} 张成片，其中 {m} 张带外观短语"),
    ("Search the library when analysing",
        "分析时检索参考图库"),
    ("The reference library could not be read ({err}) — rebuild it below.",
        "参考图库读取失败（{err}）——请在下面重建。"),
    ("This slider does nothing until a reference library is built — the 「Reference library」 section below builds one.",
        "在建好参考图库之前，这个滑杆不起作用——下面的「参考图库」一节就是用来建库的。"),
    ("WILL UPLOAD UP TO 3 MORE IMAGES per analysis call: the closest reference photos, so the model can match their look by eye as well as by words. COST: each is billed as one more image — and a revision round sends them again. They are never stored by the provider (store:false), and the rationale says how many went. Off = the references go as words only.",
        "打开后每次分析调用最多多发 3 张图：最接近的几张参考照片，让模型除了看文字也能按图对齐外观。费用：每张按多一张图计费；修订轮也会再发一次。参考图不会被提供方保存（store:false），依据里会写明发了几张。关闭 = 参考只以文字发送。"),
    ("built, but not searched: the switch above is off",
        "已建库，但不会被检索：上面的开关是关着的"),
    ("image vectors",
        "图像向量"),
    ("look phrases",
        "外观短语"),
    ("matching settings",
        "比对 RAW 参数"),
    ("🗂 RAW folder…",
        "🗂 RAW 文件夹…"),
    ("Optional: the folder your RAWs live in. On the next build each finished photo's RAW is found by its file name; when the RAW's .xmp develops to the finished photo, its settings go to the AI beside that reference. A .xmp that develops to a different picture (an older version, or work done later in Photoshop) is ignored.",
        "可选：你放 RAW 的文件夹。下次建库时按文件名为每张成片找到它的 RAW；RAW 旁边的 .xmp 渲染出来和成片对得上，它的参数才会随这张参考一起发给 AI。渲染出来是另一张图的 .xmp（旧版本，或之后在 Photoshop 里改过）不用。"),
    ("Stop looking for RAW settings",
        "不再找 RAW 参数"),
    ("no RAW folder: references go without settings",
        "没选 RAW 文件夹：参考不带参数"),
    ("{k} with RAW settings",
        "{k} 张带 RAW 参数"),
    ("reading the reference library…",
        "正在读取参考图库…"),
    ("{n} finished photos · from {path} · {m} with look phrases",
        "{n} 张成片 · 来自 {path} · {m} 张带外观短语"),
    // ── the mode page and the modes' own words (mode.rs, 2026-10-23) ──
    ("Landscape", "风景"),
    ("Portraits", "人像"),
    ("Normal", "普通"),
    ("RAW first, the full reverse-fit: zones, sky, denoise, the Lightroom sidecar",
        "RAW 为主，整套反推：分区、天空、降噪、Lightroom 侧车"),
    ("Faces first: skin tones, eyes, background blur, skin kept natural",
        "人脸优先：肤色、眼睛、背景虚化，保护皮肤不过度"),
    ("Phone or jpg snapshots, a one-click reference look, no jargon",
        "手机或 jpg 随手拍，一键参考成片，不讲术语"),
    ("For: current users", "适合：现在的用户"),
    ("For: people who photograph people", "适合：拍人的"),
    ("For: anyone who does not shoot RAW", "适合：不玩 RAW 的人"),
    ("Last used", "上次使用"),
    ("Choose a mode", "选择模式"),
    ("Switch any time with the mode button at the left of the toolbar — the open photo stays open.",
        "随时可用工具栏左侧的模式按钮切换，打开的照片不受影响。"),
    ("Back to the mode page — the open photo, its edits and the library stay as they are",
        "回到模式选择页：打开的照片、编辑和图库都保持不变"),
    // ── Normal mode's own sidebar (panels/normal.rs, 2026-10-23): plain
    // words, a separate set of keys (design-normal-mode.md §6) ──
    ("One-click look", "一键出片"),
    ("Natural", "自然还原"),
    ("Bright & clean", "明亮通透"),
    ("Warm", "暖调"),
    ("Cool night", "冷调夜景"),
    ("Film", "胶片感"),
    ("Black & white", "黑白"),
    ("Match my reference photos…", "照着我的参考照片…"),
    ("Chosen: {name}", "已选：{name}"),
    ("Look strength", "效果强度"),
    ("How strong the look is. Double-click to reset.", "效果下手多重。双击恢复默认。"),
    ("The AI looks at this photo and gives it this look — Ctrl+Z goes back",
        "AI 看这张照片，给它这种效果 — Ctrl+Z 可以撤回"),
    ("Pick a folder of photos whose look you like. They are read on this computer (the first time, a 1.5 GB model is downloaded for it); then the AI looks at this photo and up to 3 of them, each billed as one more picture.",
        "选一个装着你喜欢的效果的照片文件夹。照片在这台电脑上读取（第一次要为此下载一个 1.5 GB 的模型）；然后 AI 看这张照片和其中最多 3 张，每张按多一张图片计费。"),
    ("Pick a look, or match your own reference photos.", "选一种效果，或者照着你自己的参考照片。"),
    ("Reading your reference photos…", "正在读取参考照片…"),
    ("Reading your reference photos… {done} / {total}", "正在读取参考照片… {done} / {total}"),
    ("Making the look…", "正在出片…"),
    ("Done — Ctrl+Z goes back", "完成 — Ctrl+Z 可以撤回"),
    ("No AI key set — built-in look used", "没填密钥，用的是内置方案"),
    ("Could not read your reference photos: {err}", "参考照片读取失败：{err}"),
    ("Your reference photos are read, but the look could not start. Click 「Match my reference photos…」 again.", "参考照片已读好，但效果没能开始。请再点一次「照着我的参考照片…」。"),
    ("To make looks with AI, add a service key in Settings (⚙).", "要用 AI 出片，先在设置（⚙）里填服务密钥。"),
    ("Fine-tune", "微调"),
    ("Warmth", "冷暖"),
    ("Cooler to the left, warmer to the right; 0 is the camera's own colour.",
        "往左偏冷，往右偏暖；0 是相机拍下的颜色。"),
    ("Vividness", "鲜艳"),
    ("Back to the one-click result", "还原到一键结果"),
    ("Noise", "降噪"),
    ("AI denoise", "AI 降噪"),
    ("Cleans the grain out of the photo, and the preview shows the result — it helps night and dark phone photos most; it uses the graphics card when there is one. Turn it off to see the photo without it.",
        "去掉照片里的颗粒，预览里就能看到效果；夜景、暗处的手机照片最有用；有显卡时会用显卡。关掉就回到没降噪的照片。"),
    ("It takes a moment; the preview then shows the result, and that is what gets saved.", "要稍等；之后预览里就是降噪后的效果，保存的也是这个效果。"),
    ("Removing the grain… this takes a moment.", "正在去掉颗粒…请稍等。"),
    ("AI denoise done. Turn the switch off to see the photo without it.", "AI 降噪完成。关掉开关就能看没降噪的照片。"),
    ("AI denoise on", "AI 降噪已打开"),
    ("AI denoise off", "AI 降噪已关闭"),
    ("The first time, the noise model is downloaded (about {mb} MB).", "第一次要下载降噪模型（约 {mb} MB）。"),
    ("This download does not include the noise tool.", "这个安装包不含降噪工具。"),
    ("Save", "保存"),
    ("Save as jpg", "保存为 jpg"),
    ("Saves the photo with this look as a jpg; the original file is never changed.",
        "把这张照片按这个效果存成 jpg；原文件不会被改动。"),
    ("Quality", "画质"),
    ("High", "高"),
    ("Medium", "中"),
    ("Small file", "小文件"),
    ("Saves to the app's output folder {folder} (change it in Settings ⚙)", "存到本软件的输出文件夹 {folder}（在设置 ⚙ 里可改）"),
    ("Saves to the folder you last saved to: {folder}", "存到上次保存的文件夹：{folder}"),
    ("Asks where to save each time", "每次保存时询问位置"),
    ("Apply this look to every photo in the folder", "这个效果用到文件夹里全部照片"),
    ("Gives every photo in the open folder this look and saves each one as a jpg.",
        "给打开的文件夹里每张照片都用上这个效果，并各存一份 jpg。"),
    ("Open a folder first — the library on the left.", "先打开一个文件夹 — 在左边的图库里。"),
    ("Saved {file} to {folder}", "已把 {file} 保存到 {folder}"),
    ("{k} of them have a number added to the name, so no earlier photo was replaced.", "其中 {k} 张在文件名后加了编号，没有覆盖以前保存的照片。"),
    ("{n} photos saved to {folder}", "{n} 张照片已保存到 {folder}"),
    ("Saving every photo in the folder…", "正在保存文件夹里的全部照片…"),
    ("unsaved changes", "有改动未保存"),
    ("saved as jpg", "已保存 jpg"),
    ("Ctrl+S saves a jpg", "Ctrl+S 保存为 jpg"),
    ("AutoShade never saves into the folder your photos are in. Pick another folder.",
        "AutoShade 不会保存到照片所在的文件夹。请换一个文件夹。"),
    ("Scroll to zoom · drag to move when zoomed in · hold B to see the original",
        "滚轮缩放 · 放大后拖动移动 · 按住 B 看原图"),
    ("Before and after side by side — click again for the photo alone; hold B to see the original",
        "前后并排对比 — 再点一下只看照片；按住 B 看原图"),    // v1.17.0 — the fit prompt after 「AI generate」: reverse-fit the new ✨
    // card, and from which negative (默认原图).
    ("Reverse-fit this AI result?", "是否把这张 AI 生成结果反推成配方？"),
    ("Don't ask again after generating", "生成后不再询问"),
    ("Not now", "暂不"),
    ("Reverse-fit", "反推"),
    ("Ask after each AI generation", "每次 AI 生成后询问"),
    ("When 「AI generate」 lands a new ✨ card, ask whether to reverse-fit it and from which negative (the ▣ original unless you pick another).",
        "「AI 生成」产出新的 ✨ 变体后，询问是否反推、以哪张底片为起点（默认 ▣ 原图，可另选）。"),
    // ── the Workshop (mode.rs, panels/workshop.rs, 2026-11-28): plain
    // words, no control names ──
    ("Workshop",
        "工坊"),
    ("Say what you want in your own words, and the AI does it with the app's own tools",
        "说出你想要的样子，AI 用软件里现成的功能去做"),
    ("For: anyone who would rather talk than move sliders",
        "适合：不想拖滑杆的人"),
    ("Say what you would like done in the box on the right.",
        "在右边的框里说你想改成什么样。"),
    ("Drag a box to point at an area · scroll to zoom · hold B to see the original",
        "拖一个框指出某块地方 · 滚轮缩放 · 按住 B 看原图"),
    ("box {w}×{h}% — say what to do with this area (click to clear)",
        "框了 {w}×{h}% — 说说这块要改成什么样（点击清除）"),
    ("Conversation",
        "对话"),
    ("Say what you would like done to the photo — for example, “make the sky a little darker”.",
        "说说你想把照片改成什么样，比如「天空再暗一点」。"),
    ("Refine",
        "精修"),
    ("Let the AI look at the result and improve it over a few more rounds — this uses more paid calls",
        "让 AI 看着结果再改几轮，会多用付费调用"),
    ("Working…",
        "正在处理…"),
    ("Here is the plan:",
        "我打算这样做："),
    ("No paid calls",
        "不用付费调用"),
    ("Paid calls: {n}",
        "付费调用：{n} 次"),
    ("Continue",
        "继续"),
    ("You said go ahead.",
        "你说了继续。"),
    ("You cancelled this.",
        "你取消了这一步。"),
    ("Type here — Enter sends, Shift+Enter starts a new line",
        "在这里输入：Enter 发送，Shift+Enter 换行"),
    ("This conversation: 1 paid call",
        "本次对话：已用 1 次付费调用"),
    ("This conversation: {n} paid calls",
        "本次对话：已用 {n} 次付费调用"),
    ("Stop",
        "停止"),
    ("Stop what is running now — no more paid calls start after this",
        "停下正在做的事，之后不会再发出付费调用"),
    ("Send",
        "发送"),
    ("Bench",
        "台面"),
    ("The photos this conversation can use — call them A, B, C… when you talk",
        "这次对话能用的照片，说话时用 A、B、C… 指它们"),
    ("No photo yet — add one, or open one from the toolbar.",
        "还没有照片：加一张，或者用工具栏打开。"),
    ("Take this photo off the bench",
        "把这张照片从台面移除"),
    ("+ Add photo…",
        "+ 加照片…"),
    // ── the Workshop's driver (panels/workshop_run.rs, workshop_steps.rs,
    // 2026-11-28): the steps in plain words, what each came to, why one
    // could not run ──
    ("New conversation",
        "新对话"),
    ("Start the conversation over — the photo, its edits and its cards stay as they are",
        "重新开始对话：照片、它的调整和版本卡片都不动"),
    ("Open a photo first — the workshop works on the photo on the canvas.",
        "先打开一张照片：工坊改的是画布上的那张。"),
    ("Working out what to do…",
        "正在安排要做的事…"),
    ("The photo on the canvas changed while I was working it out — say it again for this one.",
        "我在想的时候画布上换了照片，请对这张再说一遍。"),
    ("The AI could not answer: {why}",
        "AI 没能回答：{why}"),
    ("Refining with the AI's check — at most {n} paid calls",
        "正在精修，AI 会检查并返工，最多用 {n} 次付费调用"),
    ("All right — none of that was done.",
        "好的，这些都没有做。"),
    ("Change the look: “{words}”",
        "调整样子：“{words}”"),
    ("Change the look, with the AI checking and reworking it: “{words}”",
        "调整样子，AI 检查并返工：“{words}”"),
    ("Set {what}",
        "调整：{what}"),
    ("Change the framing",
        "改构图"),
    ("Remove the noise with AI, into a new version card",
        "用 AI 降噪，做成一张新的版本卡片"),
    ("Merge this photo with {frames} into a new version card",
        "把这张和 {frames} 合成一张新的版本卡片"),
    ("Find and heal spots",
        "找出斑点并修掉"),
    ("Heal the area in the box",
        "修补框里的地方"),
    ("Have the image model redraw an area: “{words}”",
        "让生图模型重画一块地方：“{words}”"),
    ("Have the image model remove what is in the box",
        "让生图模型去掉框里的东西"),
    ("Generate a new version of the whole photo: “{words}”",
        "生成整张照片的新版本：“{words}”"),
    ("Turn the generated look into an editable base layer, in a new version card",
        "把生成的样子反推成可编辑的底层，做成一张新的版本卡片"),
    ("Export a copy",
        "导出一份"),
    ("Save the develop",
        "保存调整"),
    ("Undo {n} step(s)",
        "撤销 {n} 步"),
    ("Redo {n} step(s)",
        "重做 {n} 步"),
    ("Switch to “{card}”",
        "换到“{card}”"),
    ("Go back to the photo as it opened",
        "回到照片刚打开时的样子"),
    ("Done: the develop follows your words.",
        "好了：已按你说的调整。"),
    ("Done, and checked against your words ({score}/100).",
        "好了，并按你说的检查过（{score}/100）。"),
    ("Done, but the check against your words could not be made: {why}.",
        "好了，但没能按你说的检查：{why}。"),
    ("Changed {what}.",
        "改了：{what}。"),
    ("The base layer keeps its own {what}: the Workshop adjusts the manual layer. Change that on the base layer, in the app's Landscape or Portraits mode.",
        "底层自己的{what}不变：工坊调整的是手动层。要改它，请到风景或人像模式里调整底层。"),
    ("On {n} photo(s) the base layer keeps its own {what}: the Workshop adjusts the manual layer. Change that on the base layer, in the app's Landscape or Portraits mode.",
        "有 {n} 张照片，底层自己的{what}不变：工坊调整的是手动层。要改它，请到风景或人像模式里调整底层。"),
    ("The framing is changed.",
        "构图改好了。"),
    ("Denoised into a new card, \"{card}\".",
        "降噪做成了新卡片“{card}”。"),
    ("Merged {frames} frames into a new card, \"{card}\".",
        "把 {frames} 张合成了新卡片“{card}”。"),
    ("Healed {spots} spot(s) into a new card, \"{card}\".",
        "修掉了 {spots} 处，做成新卡片“{card}”。"),
    ("Healed {spots} spot(s) on \"{card}\".",
        "在“{card}”上修掉了 {spots} 处。"),
    ("The area is regenerated in a new card, \"{card}\".",
        "那块地方重画好了，在新卡片“{card}”里。"),
    ("The area is regenerated on \"{card}\".",
        "那块地方在“{card}”上重画好了。"),
    ("A generated version is ready as a new card, \"{card}\".",
        "生成的版本好了，是新卡片“{card}”。"),
    ("The generated look is now in the sliders, in a new card, \"{card}\".",
        "生成的样子已经反推成滑杆，在新卡片“{card}”里。"),
    ("The generated look is now the base layer of a new card, \"{card}\"; the manual layer over it is empty.",
        "生成的样子已经反推成新卡片“{card}”的底层，上面的手动层是空的。"),
    ("The fit found nothing it could match, so the new card, \"{card}\", is the photo unchanged.",
        "反推没有找到能对上的地方，所以新卡片“{card}”和原照片一样。"),
    ("Exported to {path}.",
        "已导出到 {path}。"),
    ("Saved.",
        "已保存。"),
    ("Went back {n} step(s).",
        "退回了 {n} 步。"),
    ("Went forward {n} step(s).",
        "前进了 {n} 步。"),
    ("Now on \"{card}\".",
        "现在在“{card}”上。"),
    ("Back to the photograph as it opened.",
        "回到了照片刚打开时的样子。"),
    ("Waiting for you to confirm: {steps}.",
        "等你同意：{steps}。"),
    ("That did not work: {why}.",
        "没做成：{why}。"),
    ("That cannot be done as asked: {why}.",
        "没法照这样做：{why}。"),
    ("Stopped.",
        "已停止。"),
    ("I stopped here: this message used all the calls it may make.",
        "先停在这里：这一条能用的调用次数用完了。"),
    ("no photo is open",
        "没有打开照片"),
    ("the app is still busy with something else",
        "软件还在忙别的事"),
    ("\"{label}\" is the photo on the canvas itself",
        "“{label}”就是画布上的这张"),
    ("\"{label}\" is not a photo on the bench",
        "台面上没有“{label}”这张照片"),
    ("there is no box drawn on the canvas to heal",
        "画布上没有框出要修补的地方"),
    ("a fill without a box needs words saying what to change",
        "不框地方的重画，需要说明要改什么"),
    ("there is no box drawn on the canvas to fill",
        "画布上没有框出要重画的地方"),
    ("there is no generated version to take the look from",
        "没有可以反推样子的生成版本"),
    ("You closed the save dialog, so nothing was exported.",
        "你关掉了保存窗口，所以没有导出。"),
    ("{section} · {label}",
        "{section} · {label}"),
    ("{control} to {value}",
        "{control} 设为 {value}"),
    ("{control} ({value})",
        "{control}（{value}）"),
    ("{control} cannot be {value}: its slider goes from {lo} to {hi}",
        "{control} 不能设为 {value}：滑杆范围是 {lo} 到 {hi}"),
    ("there is nothing to undo",
        "没有可撤销的"),
    ("there is nothing to redo",
        "没有可重做的"),
    ("there is no card named \"{card}\"",
        "没有名为“{card}”的卡片"),
    ("the AI edit could not be used, so only a simple exposure fix was applied",
        "AI 调整没能用上，只做了基本的曝光修正"),
    ("the whole frame",
        "整张"),
    ("the sky",
        "天空"),
    ("the ground",
        "地面"),
    ("the subject",
        "主体"),
    ("the box you drew",
        "你画的框"),
    ("that area",
        "那块地方"),
    (", ",
        "、"),
    ("Measure how photo {other} lines up with this one: {areas}",
        "量一下照片 {other} 和这张对不对得上：{areas}"),
    ("a look runs only inside an each",
        "套用样子只能在逐张处理里用"),
    ("Give it this photo's look",
        "套用这张照片的样子"),
    ("On each of the {n} other photo(s) on the bench",
        "对台面上另外 {n} 张照片逐张"),
    ("On each of the {n} other photo(s) of the folder",
        "对文件夹里另外 {n} 张照片逐张"),
    ("On each other photo on the bench",
        "对台面上其余每张照片"),
    ("On each other photo of the folder",
        "对文件夹里其余每张照片"),
    ("{whom}: {steps}; then save its develop",
        "{whom}：{steps}；然后保存它的调整"),
    ("The photo has the look of the canvas card now.",
        "这张现在是画布上那张卡片的样子了。"),
    ("Done on {done} of {photos} photo(s).",
        "{photos} 张里做完了 {done} 张。"),
    ("{n} left out: they have unsaved changes in the window.",
        "{n} 张没有动：窗口里有它们没保存的改动。"),
    ("{n} failed; the first: {why}.",
        "{n} 张没做成；第一张的原因：{why}。"),
    ("Stopped after {done} of {photos} photo(s); the finished ones keep their new develop.",
        "停下了：{photos} 张里做完了 {done} 张，做完的留着新的调整。"),
    ("There is no folder open to work through.",
        "没有打开的文件夹可以逐张处理。"),
    ("Modules",
        "模块"),
    ("Let the Workshop write and run its own tools (experimental)",
        "让工坊自己写工具、自己用（试验）"),
    ("Photo-editing tools the Workshop writes when you ask; they run inside the app, read and write nothing else, and make no paid call when used",
        "你开口，工坊就写一个修图工具；它只在软件里面跑，不读也不写别的东西，用的时候不花钱"),
    ("Delete this module — it cannot be brought back; the cards it made stay",
        "删掉这个工具——删了就找不回来；它做出来的卡片还留着"),
    ("This module cannot be used: {why}",
        "这个工具用不了：{why}"),
    ("Run…",
        "运行…"),
    ("Put this module on the plan card; it runs when you continue",
        "把这个工具先列出来等你点头；你点继续它才运行"),
    ("the whole photo",
        "整张照片"),
    ("the main subject",
        "主体"),
    ("the box",
        "框里"),
    ("Make the module “{title}” and try it on a small copy",
        "做一个工具“{title}”，先在小图上试一下"),
    ("Run “{title}” on {area}, into a new version card",
        "对{area}用“{title}”，结果放进一张新的版本卡片"),
    ("Delete the module “{name}”",
        "删掉工具“{name}”"),
    ("Custom modules are switched off: turn them on under Modules, below the bench.",
        "自制工具没有打开：在台面下面的“模块”里打开。"),
    ("Made the module “{title}”; tried on a small copy of this photo it changed {changed} % of the pixels. The photo itself is unchanged.",
        "做好了工具“{title}”；在这张照片的小图上试了一下，改了 {changed}% 的像素。照片本身没动。"),
    ("Ran “{title}” into a new card, “{card}” ({changed} % of the pixels changed).",
        "用“{title}”做了一张新卡片“{card}”（改了 {changed}% 的像素）。"),
    ("{n} pixel came out as no number and kept the photo's own value.",
        "有 {n} 个像素算出来不是数，保留了照片原来的样子。"),
    ("{n} pixels came out as no number and kept the photo's own value.",
        "有 {n} 个像素算出来不是数，保留了照片原来的样子。"),
    ("Deleted the module “{name}”; the cards it made stay.",
        "删掉了工具“{name}”；它做出来的卡片还留着。"),
    ("“{title}” tried on a small copy of this photo",
        "“{title}”在这张照片小图上试的样子"),
    ("there is no box drawn on the canvas",
        "画布上没有画框"),
    // The built-in modules' rows (workshop_builtin.rs, custom/builtin.rs).
    ("Open a photo first.",
        "先打开一张照片。"),
    ("Needs a second photo on the bench: add one with + Add photo.",
        "台面上还要再有一张照片：用“+ 加照片”加一张。"),
    ("Waits until the Workshop has finished what it is doing.",
        "等工坊把手上的事做完再用。"),
    ("built in",
        "自带"),
    ("Photo {letter}",
        "照片 {letter}"),
    ("Choose the other photo",
        "选另一张照片"),
    ("Also from, where the other photo does not reach:",
        "另一张照片没拍到的地方，用这些照片补上："),
    ("More photos taken at the same moment that cover an edge of the frame the other photo misses",
        "同一时刻拍的别的照片，能补上另一张照片没拍到的画面边上"),
    ("Tools the Workshop writes are switched off: the box above turns them on. The built-in ones above work either way.",
        "工坊自己写的工具现在没打开：勾上上面的框就打开了。上面自带的工具开不开都能用。"),
    ("Two-photo composite",
        "两张照片合成"),
    ("Bring part of another photo on the bench into this one, with its light, grain and haze matched, as a new card. Measure first to see how well the two line up.",
        "把台面上另一张照片的一部分放进这张，光线、颗粒和发灰都配好，做成一张新卡片。可以先量一下两张对不对得上。"),
    ("Match the light",
        "配好光线"),
    ("Match the grain",
        "配好颗粒"),
    ("Take off the haze",
        "去掉发灰"),
    ("Measure",
        "量一下"),
    ("See how well the two photos line up first; nothing changes",
        "先看看两张照片对不对得上；什么都不改"),
    ("Put the composite on the plan card; it runs when you continue",
        "把合成先列出来等你点头；你点继续它才运行"),
    ("its light matched",
        "配好光线"),
    ("its grain matched",
        "配好颗粒"),
    ("its haze taken off",
        "去掉发灰"),
    ("Put {area} of photo {other} into this photo, as a new version card",
        "把照片 {other} 的{area}放进这张，做成一张新的版本卡片"),
    ("{put} ({with})",
        "{put}（{with}）"),
    (" ({px} px off)",
        "（差 {px} 像素）"),
    ("{area} lines up pixel for pixel{off}",
        "{area}能逐像素对齐{off}"),
    ("{area} lines up in outline only{off}",
        "{area}只有轮廓对得上{off}"),
    ("{area} does not line up",
        "{area}对不上"),
    ("photo {other} is not on the bench",
        "台面上没有照片 {other}"),
    ("photo {other} is the photo on the canvas itself",
        "照片 {other} 就是画布上的这张"),
    ("no box is drawn on the photo",
        "照片上没有画框"),
    ("{area} needs the AI area finder, and it is not available",
        "{area}要用 AI 找出来，但现在用不了"),
    ("the AI area finder could not find {area}: {why}",
        "AI 没能找出{area}：{why}"),
    ("{area} covers under 1 % of the frame",
        "{area}占画面不到 1%"),
    ("the edge of {area} cannot be placed on the other photo",
        "{area}的边在另一张上对不上位置"),
    ("the other photo covers only {pct} % of this one",
        "另一张只盖住这张的 {pct}%"),
    ("the photos differ in size ({a} and {b}), and a stack needs one framing",
        "两张尺寸不同（{a} 和 {b}），堆栈要同一个构图"),
    ("the photos are not in one lens frame, and a stack needs one",
        "两张不在同一个镜头画面里，堆栈要求一致"),
    ("photo {photo} could not be read: {why}",
        "照片 {photo} 读不出来：{why}"),
    ("stopped",
        "已停止"),
    ("Measured photo {other} on this one: {regions}; the exposures differ by {ev} EV.",
        "量了照片 {other} 和这张：{regions}；两张曝光差 {ev} EV。"),
    ("In photo {other}, {area} does not line up pixel for pixel, so its detail cannot be borrowed; it can only be put in whole.",
        "照片 {other} 的{area}不能逐像素对齐，所以用不上它的细节，只能整块放进来。"),
    ("About {share} % of {area} is seen from another viewpoint in photo {other}: the same detail sits about {px} px away there; no step can undo that.",
        "{area}里约 {share}% 在照片 {other} 里是从另一个角度看到的：同样的细节在那里偏开约 {px} 像素，哪一步都改不了。"),
    ("About {share} % of {area} shows different detail in photo {other}: no nearby shift matches it.",
        "{area}里约 {share}% 在照片 {other} 里是不同的细节：在附近哪个位置都对不上。"),
    ("About {share} % of {area} has too little detail above the noise to compare the two photos there.",
        "{area}里约 {share}% 的细节没比噪点高多少，两张在那里没法比。"),
    ("About {share} % of {area} is lit differently in photo {other}; matching the light cannot fully fix that.",
        "{area}里约 {share}% 在照片 {other} 里光照不一样，配光没法完全补上。"),
    ("{share} % of {area} lies outside photo {other} and keeps this photo's pixels.",
        "{area}里有 {share}% 在照片 {other} 的画面外，保留这张自己的像素。"),
    ("Put {area} of photo {other} into a new card, \"{card}\" ({share} % of the frame).",
        "把照片 {other} 的{area}放进了新卡片“{card}”（占画面 {share}%）。"),
    ("The grain of {area} now matches its surroundings ({before}x before, {after}x after).",
        "{area}的颗粒已经和周围一致（之前 {before} 倍，现在 {after} 倍）。"),
    ("Haze taken off {area}: {removed} % of full light removed.",
        "{area}去掉了发灰的那层光：减掉满亮度的 {removed}%。"),
    ("Composite {n}",
        "合成 {n}"),
    ("Photo {photo} filled {share} % of the frame where photo {other} does not reach; where the two overlap they sit {joined} px apart in the median.",
        "照片 {photo} 补上了照片 {other} 够不到的地方，占画面 {share}%；两张重叠的地方中位相差 {joined} 像素。"),
    ("Photo {photo} was left out of the fill: {why}.",
        "照片 {photo} 没有用来补：{why}。"),
    ("{put}, filling where it does not reach from photo {photos}",
        "{put}，它够不到的地方用照片 {photos} 补上"),
    ("Where photo {other} and this one disagree: red is seen from another viewpoint, yellow is lit differently, blue is different content, pale grey has too little detail to compare, violet lies outside photo {other}.",
        "照片 {other} 和这张哪里对不上：红色是从另一个角度看到的，黄色是光照不一样，蓝色是内容不同，浅灰是细节太少、没法比，紫色在照片 {other} 的画面外。"),
    ("I measured first, so the rest of that plan did not run; I am working it out again with what I found.",
        "我先量了一下，所以后面的几步没有做；正按量到的结果重新安排。"),
    ("Along {share} % of the skyline there was nothing to measure the fit on, so the position there is estimated.",
        "天际线上有 {share}% 没有可量的东西，那里的位置是估出来的。"),
    ("{share} % of the haze found on {area} was left in place: taking off more would bring out noise.",
        "{area}上找到的发灰有 {share}% 留着没去：再去就会把噪点带出来。"),
    ("No haze was found on {area}, so none was taken off.",
        "{area}上没找到发灰，所以没有去。"),
    ("The haze was not taken off: this photo has no sky to read its colour from.",
        "没有去掉发灰：这张没有天空，读不出发灰的颜色。"),
    ("The haze was not taken off: photo {other} shows no sky just above the horizon to read its colour from.",
        "没有去掉发灰：照片 {other} 在地平线上方没有天空，读不出发灰的颜色。"),
    ("The haze was not taken off: only {rows} row of ground could be measured, and it takes 3.",
        "没有去掉发灰：地面只有 {rows} 行能量，至少要 3 行。"),
    ("The haze was not taken off: only {rows} rows of ground could be measured, and it takes 3.",
        "没有去掉发灰：地面只有 {rows} 行能量，至少要 3 行。"),
    ("The haze was not taken off: the ground does not fade with distance the way haze does (misfit {misfit}, at most 0.05).",
        "没有去掉发灰：地面随距离变淡的样子不像发灰（偏差 {misfit}，最多 0.05）。"),
    ("The haze was not taken off: its measure of the ground ran to the end of the range it tries, so it cannot be trusted.",
        "没有去掉发灰：对地面的测量落到了所试范围的边上，结果靠不住。"),
    ("The light of {area} was matched with one ratio per colour: a finer match did no better on the parts held back to test it ({flat} against {best}).",
        "{area}的光线是每种颜色用一个比例配的：更细的配法在留出来检验的部分上并没有更好（{flat} 对 {best}）。"),
    ("The light of {area} was matched with one ratio per colour: at {share} % of the frame it is too small to test a finer match.",
        "{area}的光线是每种颜色用一个比例配的：它只占画面 {share}%，太小，没法检验更细的配法。"),
    ("{count} light of this photo was kept out of the light match.",
        "这张照片里有 {count} 处自己的亮光没有算进配光。"),
    ("{count} lights of this photo were kept out of the light match.",
        "这张照片里有 {count} 处自己的亮光没有算进配光。"),
    ("this photo has no sky reaching its top edge, and the alignment hangs on the skyline",
        "这张照片没有连到顶边的天空，而对齐要靠天际线"),
    ("the two skylines match best at the edge of what was tried, so the match cannot be trusted",
        "两条天际线最对得上的位置落在所试范围的边上，这个结果靠不住"),
    ("the two skylines do not have the same shape (similarity {sim}, at least 0.80 needed)",
        "两条天际线形状不一样（相似度 {sim}，至少要 0.80）"),
    ("the skyline fits in more than one place",
        "天际线能对上的位置不止一处"),
    ("the two skylines overlap over only {pct} % of this photo's width",
        "两条天际线只重叠了这张宽度的 {pct}%"),
    ("only {good} places along the skyline could be matched (at least 12 needed)",
        "天际线上只有 {good} 处能对上（至少要 12 处）"),
    ("the composite needs about {need} MB of memory and only {free} MB is free",
        "合成大约要 {need} MB 内存，现在只剩 {free} MB"),
    ("Click the picture or press Esc to close it", "点一下图片或按 Esc 关掉"),
    ("Click to close the large picture", "点一下关掉大图"),
    ("Click to see it large over the photo", "点一下在照片上看大图"),
    ("{step}, after {photos}", "{step}，参照 {photos}"),
    ("{step}, with photo {photo} as the reference", "{step}，以照片 {photo} 为参照"),
    ("the image endpoint's template has no place for a reference picture: add the {reference} placeholder to its images, after {image}", "图像接口的模板里没有放参照图的位置：在它的 images 里、{image} 之后加上 {reference} 占位符"),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// macOS says Cmd, and this app's bindings always meant Cmd there.
    ///
    /// Every shortcut is `egui::Modifiers::COMMAND`, which egui maps to Command
    /// on a Mac and Ctrl everywhere else, so the hint strings were naming a key
    /// the app does not listen for on exactly one platform.
    #[test]
    fn the_modifier_label_follows_the_platform_the_bindings_already_use() {
        let hint = tr(Lang::En, "Ctrl+O · or drag a file into the window");
        if cfg!(target_os = "macos") {
            assert_eq!(hint, "Cmd+O · or drag a file into the window");
        } else {
            assert_eq!(
                hint, "Ctrl+O · or drag a file into the window",
                "no Windows or Linux string may move for this"
            );
        }
        // The Chinese side goes through the same rewrite: the translations
        // spell the modifier in ASCII too.
        assert_eq!(
            tr(Lang::Zh, "Ctrl+O · or drag a file into the window").contains("Ctrl+"),
            !cfg!(target_os = "macos")
        );
        // A string naming no modifier comes back untouched on every platform —
        // and as the SAME bytes, not an interned copy.
        assert_eq!(tr(Lang::En, "Cancel"), "Cancel");
        assert!(std::ptr::eq(tr(Lang::En, "Cancel"), "Cancel"));
    }

    #[test]
    fn a_value_containing_placeholder_syntax_is_not_reinterpreted() {
        // The old sequential replace expanded {dir} first, then the {count}
        // pass rewrote the placeholder-looking text INSIDE the directory name.
        let s = trf(
            Lang::En,
            "{dir} · {count} photos",
            &[("dir", "D:/packs/{count}"), ("count", "3")],
        );
        assert_eq!(s, "D:/packs/{count} · 3 photos");
    }

    #[test]
    fn a_dropped_or_unknown_placeholder_stays_visible() {
        let s = trf(Lang::En, "saved → {path}", &[]);
        assert_eq!(s, "saved → {path}");
        let s = trf(Lang::En, "brace {", &[]);
        assert_eq!(s, "brace {");
    }

    #[test]
    fn repeated_placeholders_all_expand() {
        let s = trf(Lang::En, "{n} of {n}", &[("n", "2")]);
        assert_eq!(s, "2 of 2");
    }

    /// Every Chinese value is real Chinese, in the character classes this file
    /// already uses.
    ///
    /// S1 shipped 16 values that were UTF-8 Chinese bytes DECODED AS GBK: the
    /// text was still valid UTF-8 (so nothing failed to compile, and nothing
    /// failed to render) but it read as unrelated hanzi, two values carried
    /// U+FFFD where a byte pair had no GBK mapping at all, and the shipped SC
    /// font subset then grew 47 KB carrying the garbage glyphs. A console
    /// encoding accident is invisible to every other gate in this repo, so it
    /// gets its own.
    ///
    /// The allowed set is DERIVED from the catalogue, not hand-listed: CJK, plus
    /// exactly the non-ASCII symbols the ENGLISH keys already carry. So a
    /// translation may introduce hanzi and nothing else, and the list cannot
    /// drift away from what the UI actually renders.
    ///
    /// MUTATION: put any single mojibake value back and this fails, naming it.
    #[test]
    fn every_chinese_value_is_real_chinese_and_not_a_console_encoding_accident() {
        // U+FFFD is the unambiguous half: a byte sequence that had no mapping
        // at all in the codepage it was mangled through.
        for (en, zh) in ZH_ENTRIES {
            assert!(
                !zh.contains('\u{FFFD}'),
                "the Chinese for {en:?} carries U+FFFD - it was written through a non-UTF-8 \
                 console; rewrite it with an explicit UTF-8 write"
            );
        }
        // ...and the rest by character class, DERIVED from the catalogue rather
        // than hand-listed: a Chinese value may introduce CJK, and every other
        // non-ASCII character in it must already appear on the ENGLISH side.
        // The English keys are authored in Rust source that no console
        // re-encoded, so they are the trustworthy half, and every symbol the UI
        // renders in a translation (the middot, the ellipsis, the arrows, the
        // toolbar emoji) reaches it from there.
        let symbols: std::collections::BTreeSet<char> =
            ZH_ENTRIES.iter().flat_map(|(en, _)| en.chars()).filter(|c| !c.is_ascii()).collect();
        // The same ranges `scripts/subset_gui_fonts.py` embeds.
        let is_cjk = |c: char| matches!(c as u32, 0x2E80..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF);
        for (en, zh) in ZH_ENTRIES {
            if let Some(bad) =
                zh.chars().find(|c| !c.is_ascii() && !is_cjk(*c) && !symbols.contains(c))
            {
                panic!(
                    "the Chinese for {en:?} contains U+{:04X} {bad:?}, which is neither CJK nor \
                     a symbol any English key uses",
                    bad as u32
                );
            }
        }
        // DELIBERATE NON-CHECK: an all-ASCII value is not an error. "AI" is
        // "AI" in the Chinese UI, and a rule demanding a hanzi in every value
        // would force a worse translation of an acronym.
    }
}

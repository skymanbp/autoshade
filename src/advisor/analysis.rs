//! The ANALYSIS role's one vision entry (owner ruling 2026-11-21: Settings
//! keep two AI roles, image generation and analysis, and EVERY large-model
//! call except image generation belongs to analysis).
//!
//! The proposer and its revision rounds, AI adjust, the visual judge (single
//! judgement and the two-develop choice), the AI edit, the style prompt
//! and the retouch spot finder all come here; none of them chooses a model, a
//! key or an endpoint. [`AnalysisRole`] reads them from the analysis settings
//! and dispatches on the provider:
//!   * `api` — `advisor::post_vision` with the analysis key, base URL, model,
//!     effort and API style (`auto` learns `/responses` vs
//!     `/chat/completions` per base URL);
//!   * `oauth` — the local `claude` CLI (`claude_vision.rs`).
//!
//! The image role's key, base URL and model are never read here.

use crate::config::Config;

use super::claude::ClaudeProvider;
use super::{AdvisorError, ApiFamily, VisionRequest};

/// What a caller reports when the analysis role cannot be asked: the `api`
/// provider with no key. Named in `AdvisorError::Missing`.
pub(crate) const MISSING_ANALYSIS_KEY: &str =
    "the analysis API key (set it in Settings, or AUTOSHADE_ANALYSIS_API_KEY — or switch the \
     analysis provider to OAuth)";

enum Route {
    Api { key: String, base: String, family: ApiFamily, model: String },
    Oauth(ClaudeProvider),
}

/// The analysis role, resolved once from the settings for one call (or one
/// analysis): where its calls go and with which tier.
pub(crate) struct AnalysisRole {
    route: Route,
    effort: Option<String>,
}

impl AnalysisRole {
    /// The role as the settings describe it, or `Missing` when it is `api`
    /// without a key — the same predicate as `Config::analysis_ready`.
    pub(crate) fn from_config(cfg: &Config) -> Result<Self, AdvisorError> {
        let route = if cfg.analysis_is_api() {
            let key = cfg
                .analysis_api_key
                .clone()
                .ok_or_else(|| AdvisorError::Missing(MISSING_ANALYSIS_KEY.into()))?;
            Route::Api {
                key,
                base: cfg.analysis_base_url.clone(),
                family: ApiFamily::parse(&cfg.analysis_api_family),
                model: cfg.analysis_model.clone(),
            }
        } else {
            Route::Oauth(ClaudeProvider::new(cfg))
        };
        Ok(Self { route, effort: cfg.analysis_effort.clone() })
    }

    /// The configured reasoning tier (a caller that deepens it — the
    /// proposer's thinking mode — passes its own to [`Self::vision_at`]).
    pub(crate) fn effort(&self) -> Option<&str> {
        self.effort.as_deref()
    }

    /// The credential model text must never echo: the analysis key on `api`,
    /// nothing on `oauth` (the CLI's login never passes through this process).
    pub(crate) fn secrets(&self) -> Vec<&str> {
        match &self.route {
            Route::Api { key, .. } => vec![key.as_str()],
            Route::Oauth(_) => Vec::new(),
        }
    }

    /// ONE vision call at the configured tier — see [`Self::vision_at`].
    pub(crate) fn vision(
        &self,
        req: &VisionRequest,
        budget_secs: u64,
        missing: &str,
    ) -> Result<String, AdvisorError> {
        self.vision_at(req, budget_secs, self.effort(), missing)
    }

    /// ONE vision call at an explicit tier: the model's TEXT (the JSON of a
    /// structured call, the prose of a plain one). `missing` names what is
    /// absent when an `api` reply carries no answer.
    pub(crate) fn vision_at(
        &self,
        req: &VisionRequest,
        budget_secs: u64,
        effort: Option<&str>,
        missing: &str,
    ) -> Result<String, AdvisorError> {
        // No call starts once a cancel in scope is raised (`spend`).
        super::spend::check()?;
        match &self.route {
            Route::Api { key, base, family, model } => {
                super::post_vision(base, key, model, req, budget_secs, effort, *family, missing)
            }
            Route::Oauth(claude) => claude.vision(req, budget_secs, effort),
        }
    }
}

/// How the CLI and the logs name the analysis role's provider and model —
/// "calls", never "billed": on the subscription a call counts against its
/// usage, not an invoice.
pub fn describe(cfg: &Config) -> String {
    if cfg.analysis_is_api() {
        format!("analysis model, OpenAI-compatible API ({})", cfg.analysis_model)
    } else {
        format!("analysis model, Claude subscription via the claude CLI ({})", cfg.analysis_model)
    }
}

#[cfg(test)]
#[path = "analysis_tests.rs"]
mod tests;

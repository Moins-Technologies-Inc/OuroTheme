//! WCAG 2.x contrast evaluation policy and pass (`CORE-004`).

use crate::color::Rgba;
use crate::error::{ThemeError, ThemeWarning, WarningKind};
use crate::tokens::{ColorToken, Colors, ContrastTarget, Theme};
use ouro_runtime::error::Trace;
use serde::{Deserialize, Serialize};

/// Contrast validation enforcement policy (`theme.contrast_check`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(
    feature = "schema",
    derive(ouro_config::__private::schemars::JsonSchema),
    schemars(crate = "ouro_config::__private::schemars")
)]
pub enum ContrastCheckMode {
    /// Do not evaluate contrast pairs.
    Off,
    /// Report contrast violations as warnings.
    #[default]
    Warn,
    /// Reject themes with non-glass contrast violations; glass pairs stay warn-only.
    Enforce,
}

/// Evaluation result for one declared contrast pair.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContrastReport {
    /// Foreground colour token.
    pub foreground: ColorToken,
    /// Background colour or glass role.
    pub background: ContrastTarget,
    /// Worst-case WCAG 2.x contrast ratio (min over black and white backdrops).
    pub worst_ratio: f32,
    /// Minimum required contrast ratio.
    pub required: f32,
    /// Whether this pair is permanently warn-only.
    pub warn_only: bool,
    /// `true` if `worst_ratio >= required`.
    pub passed: bool,
}

/// Evaluates all declared [`Colors::CONTRAST_RULES`] against black and white worst-case backdrops.
pub(crate) fn evaluate_contrast(
    theme: &Theme,
    mode: ContrastCheckMode,
    warnings: &mut Vec<ThemeWarning>,
) -> Result<Vec<ContrastReport>, ThemeError> {
    if mode == ContrastCheckMode::Off {
        return Ok(Vec::new());
    }
    let black = Rgba::hex(0x000000);
    let white = Rgba::hex(0xFFFFFF);
    let mut reports = Vec::with_capacity(Colors::CONTRAST_RULES.len());

    for rule in Colors::CONTRAST_RULES {
        let fg = rule.foreground.get(&theme.color);
        let (bg_name, bg_color) = match rule.background {
            ContrastTarget::Color(tok) => (tok.name().to_owned(), tok.get(&theme.color)),
            ContrastTarget::Glass(role) => {
                let gp = theme.glass.get(role);
                let tint = gp.tint.unwrap_or(gp.fallback);
                (format!("glass({})", role.name()), tint)
            }
        };

        let over_black = bg_color.over(black);
        let over_white = bg_color.over(white);
        let r_black = fg.over(over_black).contrast(over_black);
        let r_white = fg.over(over_white).contrast(over_white);
        let worst_ratio = r_black.min(r_white);
        let passed = worst_ratio >= rule.min_ratio;

        reports.push(ContrastReport {
            foreground: rule.foreground,
            background: rule.background,
            worst_ratio,
            required: rule.min_ratio,
            warn_only: rule.warn_only,
            passed,
        });

        if !passed {
            tracing::warn!(
                theme = %theme.meta.name,
                token = rule.foreground.name(),
                ratio = worst_ratio,
                required = rule.min_ratio,
                warn_only = rule.warn_only,
                "contrast below threshold"
            );
            if mode == ContrastCheckMode::Enforce && !rule.warn_only {
                return Err(ThemeError::ContrastViolation {
                    foreground: rule.foreground.name().to_owned(),
                    background: bg_name,
                    ratio: worst_ratio,
                    required: rule.min_ratio,
                    trace: Trace::capture(),
                });
            }
            warnings.push(ThemeWarning {
                kind: WarningKind::ContrastBelowThreshold,
                token: rule.foreground.name().to_owned(),
                message: format!(
                    "{} on {} {:.2}:1 (< {:.2}:1){}",
                    rule.foreground.name(),
                    bg_name,
                    worst_ratio,
                    rule.min_ratio,
                    if rule.warn_only { " (warn-only)" } else { "" }
                ),
                location: None,
                warn_only: rule.warn_only,
            });
        }
    }

    Ok(reports)
}

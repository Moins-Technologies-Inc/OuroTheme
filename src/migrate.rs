//! In-memory theme format migrations (`1 -> 2`) using `ouro_config::apply_migrations`.

use crate::error::{SourceLocation, ThemeError, ThemeWarning, WarningKind};
use crate::roles::GlassRole;
use ouro_config::{KeyPath, Migration, MigrationError, MigrationOp, apply_migrations};
use ouro_runtime::error::Trace;
use std::path::Path;
use toml_edit::{Document, Item, Table, Value};

/// Current supported theme file format version.
pub(crate) const SUPPORTED_FORMAT_VERSION: u32 = 2;

/// Declarative theme format migrations (`1 -> 2`: `glass.<role>.depth.ratio` -> `divide = 1/ratio`).
pub(crate) const THEME_MIGRATIONS: &[Migration] = &[Migration {
    from: 1,
    to: 2,
    ops: &[MigrationOp::MapValue {
        key: "glass",
        map: migrate_glass_v1_to_v2,
    }],
}];

fn migrate_glass_v1_to_v2(item: &mut Item) -> Result<(), MigrationError> {
    let Some(glass_tbl) = item.as_table_mut() else {
        return Ok(());
    };
    for &role in GlassRole::ALL {
        let role_name = role.name();
        let Some(role_tbl) = glass_tbl.get_mut(role_name).and_then(Item::as_table_mut) else {
            continue;
        };
        let Some(depth_item) = role_tbl.get_mut("depth") else {
            continue;
        };
        let key_path = || {
            KeyPath::from_segments(vec![
                String::from("glass"),
                role_name.to_owned(),
                String::from("depth"),
            ])
        };
        if let Some(it) = depth_item.as_inline_table_mut() {
            if let Some(ratio_val) = it.get("ratio") {
                let ratio = value_as_positive_f64(ratio_val).ok_or_else(|| {
                    MigrationError::InvalidValue {
                        key: key_path(),
                        reason: String::from("depth.ratio must be a finite number > 0"),
                    }
                })?;
                let divide = 1.0 / ratio;
                let _ = it.remove("ratio");
                it.insert("divide", Value::from(divide));
            }
        } else if let Some(tbl) = depth_item.as_table_mut()
            && let Some(ratio_item) = tbl.get("ratio")
        {
            let ratio = ratio_item
                .as_value()
                .and_then(value_as_positive_f64)
                .ok_or_else(|| MigrationError::InvalidValue {
                    key: key_path(),
                    reason: String::from("depth.ratio must be a finite number > 0"),
                })?;
            let divide = 1.0 / ratio;
            let _ = tbl.remove("ratio");
            tbl.insert("divide", Item::Value(Value::from(divide)));
        }
    }
    Ok(())
}

fn value_as_positive_f64(v: &Value) -> Option<f64> {
    let f = if let Some(x) = v.as_float() {
        x
    } else {
        v.as_integer()? as f64
    };
    if f.is_finite() && f > 0.0 {
        Some(f)
    } else {
        None
    }
}

/// Runs in-memory migrations on `table` from `from_version` to [`SUPPORTED_FORMAT_VERSION`].
///
/// Never modifies any file on disk. Newer format versions emit a [`WarningKind::NewerFormatVersion`]
/// warning and load known tokens.
pub(crate) fn migrate_theme_table(
    table: &mut Table,
    from_version: u32,
    theme_name: &str,
    spanned: Option<(&Document<String>, Option<&Path>)>,
    warnings: &mut Vec<ThemeWarning>,
) -> Result<(), ThemeError> {
    if from_version == SUPPORTED_FORMAT_VERSION {
        return Ok(());
    }
    if from_version > SUPPORTED_FORMAT_VERSION {
        tracing::warn!(
            theme = theme_name,
            version = from_version,
            supported = SUPPORTED_FORMAT_VERSION,
            "theme format version newer than binary; loading known tokens"
        );
        warnings.push(ThemeWarning {
            kind: WarningKind::NewerFormatVersion,
            token: String::from("theme.version"),
            message: format!(
                "theme format version {from_version} is newer than supported version {SUPPORTED_FORMAT_VERSION}"
            ),
            location: None,
            warn_only: true,
        });
        return Ok(());
    }

    // Collect roles whose `depth` table carries v1 `ratio` before migration mutates them.
    let mut converted_roles: Vec<(&'static str, Option<SourceLocation>)> = Vec::new();
    if from_version == 1
        && let Some(glass_tbl) = table.get("glass").and_then(Item::as_table)
    {
        for &role in GlassRole::ALL {
            let role_name = role.name();
            if let Some(role_tbl) = glass_tbl.get(role_name).and_then(Item::as_table)
                && let Some(depth_item) = role_tbl.get("depth")
            {
                let has_ratio = depth_item
                    .as_inline_table()
                    .is_some_and(|it| it.contains_key("ratio"))
                    || depth_item
                        .as_table()
                        .is_some_and(|t| t.contains_key("ratio"));
                if has_ratio {
                    let loc = spanned.and_then(|(doc, _)| {
                        locate_key_in_doc(doc, &["glass", role_name, "depth"])
                    });
                    converted_roles.push((role_name, loc));
                }
            }
        }
    }

    apply_migrations(
        table,
        from_version,
        SUPPORTED_FORMAT_VERSION,
        THEME_MIGRATIONS,
    )
    .map_err(|err| {
        tracing::warn!(
            theme = theme_name,
            from = from_version,
            to = SUPPORTED_FORMAT_VERSION,
            error = %err,
            "theme migration failed"
        );
        ThemeError::Migration {
            name: theme_name.to_owned(),
            from: from_version,
            to: SUPPORTED_FORMAT_VERSION,
            message: err.to_string(),
            trace: Trace::capture(),
        }
    })?;

    if let Some(theme_tbl) = table.get_mut("theme").and_then(Item::as_table_mut) {
        theme_tbl.insert(
            "version",
            Item::Value(Value::from(i64::from(SUPPORTED_FORMAT_VERSION))),
        );
    }

    for (role_name, loc) in converted_roles {
        let token = format!("glass.{role_name}.depth");
        let path_prefix = spanned
            .and_then(|(_, p)| p)
            .zip(loc)
            .map(|(p, l)| format!("{}:{l} ", p.display()))
            .unwrap_or_default();
        tracing::warn!(
            theme = theme_name,
            token = %token,
            line = loc.map(|l| l.line),
            col = loc.map(|l| l.col),
            "converted v1 glass depth ratio to divide"
        );
        warnings.push(ThemeWarning {
            kind: WarningKind::MigratedToken,
            token: token.clone(),
            message: format!("{path_prefix}{token}: ratio converted to divide; check the value"),
            location: loc,
            warn_only: true,
        });
    }

    Ok(())
}

/// Locates a dotted path inside a spanned `toml_edit::Document<String>` using `ouro_config::toml::line_col`.
pub(crate) fn locate_key_in_doc(
    doc: &Document<String>,
    segments: &[&str],
) -> Option<SourceLocation> {
    let mut cur: &Item = doc.as_item();
    for (idx, seg) in segments.iter().enumerate() {
        if idx + 1 == segments.len()
            && let Some(tbl) = cur.as_table()
            && let Some((k, v)) = tbl.get_key_value(seg)
        {
            let span = v.span().or_else(|| k.span())?;
            let (line, col) = ouro_config::toml::line_col(doc.raw(), span.start);
            return Some(SourceLocation {
                line: line as usize,
                col: col as usize,
            });
        }
        if let Some(tbl) = cur.as_table() {
            cur = tbl.get(seg)?;
        } else {
            let it = cur.as_inline_table()?;
            let v = it.get(seg)?;
            let span = v.span()?;
            let (line, col) = ouro_config::toml::line_col(doc.raw(), span.start);
            return Some(SourceLocation {
                line: line as usize,
                col: col as usize,
            });
        }
    }
    None
}

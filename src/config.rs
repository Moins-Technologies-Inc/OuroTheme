//! Configuration section [`ThemeConfig`] declared via [`ouro_config::section!`]
//! under namespace `"theme"` (`CORE-004`).

use crate::roles::GlassRole;
use crate::theme_file::ContrastCheckMode;
use ouro_config::{DynamicTable, EnumMap};
use serde::{Deserialize, Serialize};
use toml_edit::{DocumentMut, Item, Table};

/// User-configured theme mode policy (`theme.mode`).
///
/// ```
/// use ouro_theme::ThemeModeConfig;
///
/// assert_eq!(ThemeModeConfig::default(), ThemeModeConfig::Dark);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(
    feature = "schema",
    derive(ouro_config::__private::schemars::JsonSchema),
    schemars(crate = "ouro_config::__private::schemars")
)]
pub enum ThemeModeConfig {
    /// Always prefer the theme's dark variant.
    #[default]
    Dark,
    /// Always prefer the theme's light variant (falls back to first available mode).
    Light,
    /// Follow [`crate::SystemAppearance::color_scheme`].
    Auto,
}

/// Output dialect for CSS theme export (`theme.export.css_dialect`).
///
/// ```
/// use ouro_theme::CssDialect;
///
/// assert_eq!(CssDialect::default(), CssDialect::Gtk4);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(
    feature = "schema",
    derive(ouro_config::__private::schemars::JsonSchema),
    schemars(crate = "ouro_config::__private::schemars")
)]
pub enum CssDialect {
    /// GTK 4 `:root` custom properties (`var(--ouro-...)`).
    #[default]
    Gtk4,
    /// GTK 3 `@define-color` declarations.
    Gtk3,
}

impl CssDialect {
    /// Stable lowercase dialect identifier (`"gtk4"` or `"gtk3"`).
    ///
    /// ```
    /// use ouro_theme::CssDialect;
    ///
    /// assert_eq!(CssDialect::Gtk4.name(), "gtk4");
    /// assert_eq!(CssDialect::Gtk3.name(), "gtk3");
    /// ```
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Gtk4 => "gtk4",
            Self::Gtk3 => "gtk3",
        }
    }
}

ouro_config::non_secret_type!(ThemeModeConfig, ContrastCheckMode, CssDialect);

ouro_config::section_type! {
    /// Automatic CSS export settings under `theme.export`.
    ///
    /// ```
    /// use ouro_theme::{CssDialect, ThemeExportConfig};
    ///
    /// let cfg = ThemeExportConfig::default();
    /// assert!(cfg.css().is_empty());
    /// assert_eq!(*cfg.css_dialect(), CssDialect::Gtk4);
    /// ```
    pub struct ThemeExportConfig {
        /// Optional destination path for automatic CSS export (empty disables export).
        css: String = String::new();
        /// Target CSS dialect (`gtk4` or `gtk3`).
        css_dialect: CssDialect = CssDialect::Gtk4;
    }
}

/// Partial token override table under `theme.overrides` with the theme-file shape.
///
/// Glass overrides are strictly keyed by [`GlassRole`] via [`EnumMap`], so
/// `theme.overrides.glass.tile` is accepted while unknown glass roles are rejected.
///
/// ```
/// use ouro_theme::ThemeOverrides;
///
/// let ovr = ThemeOverrides::default();
/// assert!(ovr.is_empty());
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(
    feature = "schema",
    derive(ouro_config::__private::schemars::JsonSchema),
    schemars(crate = "ouro_config::__private::schemars")
)]
pub struct ThemeOverrides {
    /// Palette literal overrides (`theme.overrides.palette.*`).
    pub palette: DynamicTable,
    /// ANSI colour overrides (`theme.overrides.ansi.*`).
    pub ansi: DynamicTable,
    /// Semantic colour overrides (`theme.overrides.color.*`).
    pub color: DynamicTable,
    /// Corner radius overrides (`theme.overrides.radius.*`).
    pub radius: DynamicTable,
    /// Spacing overrides (`theme.overrides.space.*`).
    pub space: DynamicTable,
    /// Minimum size overrides (`theme.overrides.size.*`).
    pub size: DynamicTable,
    /// Typography overrides (`theme.overrides.type.*`).
    #[serde(rename = "type")]
    pub typography: DynamicTable,
    /// Border width overrides (`theme.overrides.border.*`).
    pub border: DynamicTable,
    /// Opacity overrides (`theme.overrides.opacity.*`).
    pub opacity: DynamicTable,
    /// Shadow overrides (`theme.overrides.shadow.*`).
    pub shadow: DynamicTable,
    /// Motion overrides (`theme.overrides.motion.*`).
    pub motion: DynamicTable,
    /// Icon overrides (`theme.overrides.icon.*`).
    pub icon: DynamicTable,
    /// Per-role glass material overrides (`theme.overrides.glass.<GlassRole>.*`).
    pub glass: EnumMap<GlassRole, DynamicTable>,
}

ouro_config::non_secret_type!(ThemeOverrides);

impl ThemeOverrides {
    /// Returns `true` when no override subtables contain any entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.override_count() == 0
    }

    /// Returns the total number of top-level override entries across all sections.
    #[must_use]
    pub fn override_count(&self) -> usize {
        let mut n = self.palette.len()
            + self.ansi.len()
            + self.color.len()
            + self.radius.len()
            + self.space.len()
            + self.size.len()
            + self.typography.len()
            + self.border.len()
            + self.opacity.len()
            + self.shadow.len()
            + self.motion.len()
            + self.icon.len();
        for (_, tbl) in self.glass.iter() {
            n += tbl.len();
        }
        n
    }

    /// Converts all populated override subtables into a theme-shaped [`toml_edit::Table`].
    pub(crate) fn to_toml_table(&self) -> Table {
        let mut root = Table::new();
        insert_dynamic(&mut root, "palette", &self.palette);
        insert_dynamic(&mut root, "ansi", &self.ansi);
        insert_dynamic(&mut root, "color", &self.color);
        insert_dynamic(&mut root, "radius", &self.radius);
        insert_dynamic(&mut root, "space", &self.space);
        insert_dynamic(&mut root, "size", &self.size);
        insert_dynamic(&mut root, "type", &self.typography);
        insert_dynamic(&mut root, "border", &self.border);
        insert_dynamic(&mut root, "opacity", &self.opacity);
        insert_dynamic(&mut root, "shadow", &self.shadow);
        insert_dynamic(&mut root, "motion", &self.motion);
        insert_dynamic(&mut root, "icon", &self.icon);

        if !self.glass.is_empty() {
            let mut glass_tbl = Table::new();
            for (role, tbl) in self.glass.iter() {
                if !tbl.is_empty()
                    && let Ok(parsed) = tbl.to_toml_string().parse::<DocumentMut>()
                {
                    glass_tbl.insert(role.name(), Item::Table(parsed.as_table().clone()));
                }
            }
            if !glass_tbl.is_empty() {
                root.insert("glass", Item::Table(glass_tbl));
            }
        }
        root
    }
}

fn insert_dynamic(root: &mut Table, key: &str, dyn_tbl: &DynamicTable) {
    if !dyn_tbl.is_empty()
        && let Ok(parsed) = dyn_tbl.to_toml_string().parse::<DocumentMut>()
    {
        root.insert(key, Item::Table(parsed.as_table().clone()));
    }
}

ouro_config::section! {
    /// Theme selection, variant policy, overrides, scaling, contrast checking and export settings.
    ///
    /// ```
    /// use ouro_theme::{ContrastCheckMode, ThemeConfig, ThemeModeConfig};
    ///
    /// let cfg = ThemeConfig::default();
    /// assert_eq!(cfg.name(), "moinstech");
    /// assert_eq!(*cfg.mode(), ThemeModeConfig::Dark);
    /// assert_eq!(*cfg.font_scale(), 1.0);
    /// assert_eq!(*cfg.spacing_scale(), 1.0);
    /// assert_eq!(*cfg.contrast_check(), ContrastCheckMode::Warn);
    /// assert!(!*cfg.follow_high_contrast());
    /// ```
    pub struct ThemeConfig in "theme" (version = 1) {
        /// Active theme name (searched in `$XDG_CONFIG_HOME/ouro/themes` and `/usr/share/ouro/themes`).
        name: String = String::from("moinstech"), reload = hot, ui = text;
        /// Mode policy (`dark`, `light`, or `auto` following portal `color-scheme`).
        mode: ThemeModeConfig = ThemeModeConfig::Dark, reload = hot, ui = choice;
        /// Partial token overrides layered on top of the active theme, including `glass.<GlassRole>.*`.
        overrides: ThemeOverrides = ThemeOverrides::default(), reload = hot, ui = group;
        /// Global typography size multiplier (`0.5..=3.0`).
        font_scale: f32 = 1.0, range = 0.5..=3.0, reload = hot, ui = slider;
        /// Global spacing and padding multiplier (`0.5..=2.0`).
        spacing_scale: f32 = 1.0, range = 0.5..=2.0, reload = hot, ui = slider;
        /// WCAG contrast check policy (`off`, `warn`, or `enforce`; glass pairs stay warn-only).
        contrast_check: ContrastCheckMode = ContrastCheckMode::Warn, reload = hot, ui = choice;
        /// Follow portal `org.freedesktop.appearance` `contrast = 1` by selecting `variants.high_contrast`.
        follow_high_contrast: bool = false, reload = hot, ui = toggle;
        /// Automatic CSS export path and dialect settings.
        export: ThemeExportConfig = ThemeExportConfig::default(), reload = hot, ui = group;
    }
}

//! Role vocabularies (`SurfaceRole` and `GlassRole`) and the [`crate::roles!`] macro.

/// Declares a closed role enum with `ALL`, `name()`, `from_name()`, `Display`,
/// `FromStr`, `Serialize`, `Deserialize`, `impl ouro_config::KeyEnum`,
/// `impl ouro_config::NonSecret`, and (with feature `schema`) `JsonSchema`.
///
/// ```
/// use ouro_config::KeyEnum;
///
/// ouro_theme::roles! {
///     /// Example role enum.
///     pub enum DemoRole {
///         /// First role.
///         Primary = "primary",
///         /// Second role.
///         Secondary = "secondary",
///     }
/// }
///
/// assert_eq!(<DemoRole as KeyEnum>::ALL.len(), 2);
/// assert_eq!(DemoRole::Primary.name(), "primary");
/// assert_eq!(DemoRole::from_name("secondary"), Some(DemoRole::Secondary));
/// ```
#[macro_export]
macro_rules! roles {
    (
        $(#[$enum_meta:meta])*
        $vis:vis enum $name:ident {
            $(
                $(#[$var_meta:meta])*
                $variant:ident = $str_name:literal
            ),+ $(,)?
        }
    ) => {
        $(#[$enum_meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        $vis enum $name {
            $(
                $(#[$var_meta])*
                $variant,
            )+
        }

        impl $name {
            /// Every variant in canonical display and serialisation order.
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            /// Stable configuration key name of this variant.
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $str_name,)+
                }
            }

            /// Looks up a variant by its exact lowercase configuration name.
            #[must_use]
            pub fn from_name(s: &str) -> Option<Self> {
                match s {
                    $($str_name => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }

        impl core::fmt::Display for $name {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                f.write_str(self.name())
            }
        }

        impl core::str::FromStr for $name {
            type Err = $crate::error::UnknownRole;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Self::from_name(s).ok_or_else(|| $crate::error::UnknownRole {
                    enum_name: stringify!($name),
                    input: s.to_owned(),
                })
            }
        }

        impl $crate::__private::KeyEnum for $name {
            const ALL: &'static [Self] = Self::ALL;

            fn name(self) -> &'static str {
                Self::name(self)
            }
        }

        impl $crate::__private::NonSecret for $name {}

        impl $crate::__private::serde::Serialize for $name {
            fn serialize<S: $crate::__private::serde::Serializer>(
                &self,
                serializer: S,
            ) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.name())
            }
        }

        impl<'de> $crate::__private::serde::Deserialize<'de> for $name {
            fn deserialize<D: $crate::__private::serde::Deserializer<'de>>(
                deserializer: D,
            ) -> Result<Self, D::Error> {
                let s =
                    <String as $crate::__private::serde::Deserialize>::deserialize(deserializer)?;
                Self::from_name(&s).ok_or_else(|| {
                    $crate::__private::serde::de::Error::custom(format!(
                        "unknown {} '{}'",
                        stringify!($name),
                        s
                    ))
                })
            }
        }

        $crate::__roles_schema!($name { $($str_name),+ });
    };
}

#[doc(hidden)]
#[cfg(feature = "schema")]
#[macro_export]
macro_rules! __roles_schema {
    ($name:ident { $($str_name:literal),+ }) => {
        impl $crate::__private::schemars::JsonSchema for $name {
            fn schema_name() -> std::borrow::Cow<'static, str> {
                std::borrow::Cow::Borrowed(stringify!($name))
            }

            fn schema_id() -> std::borrow::Cow<'static, str> {
                std::borrow::Cow::Borrowed(concat!(module_path!(), "::", stringify!($name)))
            }

            fn json_schema(
                _generator: &mut $crate::__private::schemars::SchemaGenerator,
            ) -> $crate::__private::schemars::Schema {
                $crate::__private::schemars::json_schema!({
                    "type": "string",
                    "enum": [$($str_name),+]
                })
            }
        }
    };
}

#[doc(hidden)]
#[cfg(not(feature = "schema"))]
#[macro_export]
macro_rules! __roles_schema {
    ($name:ident { $($str_name:literal),+ }) => {};
}

roles! {
    /// Window-level surface role (`render.surfaces.<SurfaceRole>.look`, `capture.surface.<SurfaceRole>`).
    ///
    /// Exactly the five variants specified by `INTERFACES.md` (R15).
    ///
    /// ```
    /// use ouro_theme::SurfaceRole;
    ///
    /// assert_eq!(SurfaceRole::ALL.len(), 5);
    /// assert_eq!(SurfaceRole::Panel.name(), "panel");
    /// assert_eq!(SurfaceRole::from_name("tile"), None);
    /// ```
    pub enum SurfaceRole {
        /// Status bar surface.
        Bar = "bar",
        /// Control centre or side panel surface.
        Panel = "panel",
        /// Transient popup or popover surface.
        Popup = "popup",
        /// Hover tooltip surface.
        Tooltip = "tooltip",
        /// On-screen display surface.
        Osd = "osd",
    }
}

roles! {
    /// Shape-level glass material role (`glass.<GlassRole>.*`, `theme.overrides.glass.<GlassRole>.*`).
    ///
    /// ```
    /// use ouro_theme::GlassRole;
    ///
    /// assert_eq!(GlassRole::ALL.len(), 8);
    /// assert_eq!(GlassRole::Tile.name(), "tile");
    /// ```
    pub enum GlassRole {
        /// Status bar capsule.
        Bar = "bar",
        /// Module pill inside a bar.
        Pill = "pill",
        /// Full-panel glass surface.
        Panel = "panel",
        /// Control centre tile.
        Tile = "tile",
        /// Popup shape.
        Popup = "popup",
        /// Tooltip shape.
        Tooltip = "tooltip",
        /// On-screen display shape.
        Osd = "osd",
        /// Slider or switch knob.
        Knob = "knob",
    }
}

# ouro-theme feature matrix

Status values: Planned, In progress, Review, Done. Every row links its plan in the OuroHub repository (`plans/ouro-core/`); the plan holds the acceptance criteria and the target tests.

| ID | Feature | Plan | Status |
|---|---|---|---|
| CORE-004 | Design tokens and themes as data (`ouro-theme`: roles, `Rgba`, `GlassParams`, `tokens!`, embedded MoinsTech preset, `ThemeStore`, CSS/TUI exports, CLI) | [CORE-004-ouro-theme.md](https://github.com/Moins-Technologies-Inc/OuroHub/blob/main/plans/ouro-core/CORE-004-ouro-theme.md) | In progress (slice 1 in review; slices 2–4 tracked in #3, #4, #5) |

## Slice 1 (issue #2)

| Part | Acceptance (CORE-004) | Tests |
|---|---|---|
| Crate scaffold (`x86_64-unknown-linux-gnu`, `#![forbid(unsafe_code)]`, `#![doc(test(attr(forbid(unsafe_code))))]`, D2 clippy, 7-day cooldown) | 12 | `cargo clippy --all-targets`, `cargo test --doc` across feature sets |
| `Rgba` colour maths, hex parser with byte offsets, `over`, WCAG 2.x `contrast`, typed `ColorError`/`ThemeError` with `ouro_runtime::error::Trace` | 5 | `tests/color_and_roles.rs` |
| `roles!` macro, `SurfaceRole` (`bar, panel, popup, tooltip, osd`), `GlassRole` (`bar, pill, panel, tile, popup, tooltip, osd, knob`), `impl ouro_config::KeyEnum` | 10 (role vocabulary) | `tests/color_and_roles.rs` |
| `GlassParams`, `DepthRule::{Fixed, Divide}`, `BaseMaterial`, `Tone`, `ToneRef`, `ShadowParams`, `Radius`, `GlassSet::get` | 1c | `tests/inventory_glass.rs`, `tests/color_and_roles.rs` |
| `tokens!` macro, immutable `Theme`, FNV-1a `fingerprint()`, contrast rules (`warn_only` on glass pairs), `SystemAppearance`/`ColorScheme`/`Contrast` | 5, 6 | `tests/color_and_roles.rs`, `tests/golden_and_props.rs` |
| Embedded MoinsTech format-v2 preset (`themes/moinstech.toml`), pure `toml_edit` parser/resolver | 1, 1b, 1c | `tests/inventory_mcc.rs`, `tests/inventory_grassfield.rs`, `tests/inventory_glass.rs`, `tests/golden_and_props.rs` |

Not in slice 1 (later slices): `ThemeConfig` (`ouro_config::section!`), `ThemeStore` file-path search/watching/hot reload, `theme.overrides.*` layering, `theme.mode = auto` live reload, format 1 -> 2 migration (#3); CSS (GTK4/GTK3), terminal RGB and ANSI exports with D5 backup/overwrite protection (#4); `ouro_theme::cli` (#5); headless visual comparison (acceptance 9).

//! Pure GPUI presentation layer: embedded assets, localization, theme, primitives, and views.

// GPUI geometry/view-builder code: short coordinate names and long element chains are idiomatic.
#![allow(
    clippy::many_single_char_names,
    clippy::too_many_lines,
    clippy::unused_self
)]

rust_i18n::i18n!("../../assets/locales", fallback = "en");

pub mod assets;
mod home;
pub mod i18n;
mod inspector;
mod mindmap_camera;
mod mindmap_commands;
mod mindmap_controls;
mod mindmap_dnd;
mod mindmap_files;
mod mindmap_node;
mod mindmap_paint;
mod mindmap_present;
mod mindmap_timeline;
pub mod mindmap_view;
mod outline;
mod palette;
pub mod panels;
pub mod primitives;
mod shell;
pub mod studio;
pub mod text_input;
pub mod theme;
pub mod workspace_view;

pub use assets::EmbeddedAssets;
pub use i18n::init_i18n;
pub use mindmap_view::init_keys;
pub use theme::apply_theme;
pub use workspace_view::WorkspaceView;

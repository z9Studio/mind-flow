//! Pure domain models, settings, and typed errors independent of UI and I/O.

pub mod editor;
pub mod error;
pub mod layout;
pub mod mindmap;
pub mod models;
pub mod search;
pub mod settings;
mod templates;
pub mod time;
pub mod viewport;

pub use editor::{Dir, Editor};
pub use error::CoreError;
pub use layout::{Layout, NodeBox, boundary_rects, layout};
pub use mindmap::{DropAt, MAX_STYLE, MAX_TOPICS, MindMap, Status, Topic, TopicId};
pub use models::{MAX_TITLE_LEN, NewNote, Note};
pub use search::fuzzy_filter;
pub use settings::{AppConfig, RecentFile, ThemePreference, WindowGeometry};
pub use templates::{TEMPLATES, build_template};
pub use time::{format_day, format_unix_timestamp, format_utc_timestamp, parse_day, today};
pub use viewport::Viewport;

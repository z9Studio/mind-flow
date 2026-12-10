use serde::{Deserialize, Serialize};

const MIN_WINDOW_WIDTH: f32 = 640.0;
const MIN_WINDOW_HEIGHT: f32 = 480.0;
const DEFAULT_WINDOW_WIDTH: f32 = 1440.0;
const DEFAULT_WINDOW_HEIGHT: f32 = 900.0;

/// User-selected application theme mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

/// Persisted window dimensions.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowGeometry {
    pub width: f32,
    pub height: f32,
}

impl Default for WindowGeometry {
    fn default() -> Self {
        Self {
            width: DEFAULT_WINDOW_WIDTH,
            height: DEFAULT_WINDOW_HEIGHT,
        }
    }
}

impl WindowGeometry {
    /// Clamps window dimensions to safe minimum bounds.
    #[must_use]
    pub fn clamped(self) -> Self {
        let width = if self.width.is_finite() {
            self.width.max(MIN_WINDOW_WIDTH)
        } else {
            DEFAULT_WINDOW_WIDTH
        };
        let height = if self.height.is_finite() {
            self.height.max(MIN_WINDOW_HEIGHT)
        } else {
            DEFAULT_WINDOW_HEIGHT
        };
        Self { width, height }
    }
}

/// A map file opened or saved recently, shown on the Home dashboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentFile {
    pub path: String,
    pub title: String,
    pub topics: usize,
    /// Unix seconds of the last open or save.
    pub opened: i64,
}

const MAX_RECENT: usize = 12;

/// Top-level user configuration persisted to disk.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub theme: ThemePreference,
    pub locale: String,
    pub window: WindowGeometry,
    pub recent: Vec<RecentFile>,
}

impl AppConfig {
    /// Puts `file` first, dropping any older entry for the same path and capping the list.
    pub fn touch_recent(&mut self, file: RecentFile) {
        self.recent.retain(|r| r.path != file.path);
        self.recent.insert(0, file);
        self.recent.truncate(MAX_RECENT);
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: ThemePreference::default(),
            locale: "en".to_owned(),
            window: WindowGeometry::default(),
            recent: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_touch_recent_dedupes_moves_to_front_and_caps() {
        let mut c = AppConfig::default();
        let f = |n: usize| RecentFile {
            path: format!("/m/{n}"),
            title: n.to_string(),
            topics: n,
            opened: 0,
        };
        for n in 0..20 {
            c.touch_recent(f(n));
        }
        c.touch_recent(f(15));
        assert_eq!(c.recent.len(), MAX_RECENT);
        assert_eq!(c.recent[0].path, "/m/15");
        assert_eq!(c.recent.iter().filter(|r| r.path == "/m/15").count(), 1);
    }

    use super::*;

    #[test]
    fn test_window_bounds_clamped_to_minimum() {
        let clamped = WindowGeometry {
            width: 100.0,
            height: -5.0,
        }
        .clamped();
        assert!(clamped.width >= MIN_WINDOW_WIDTH);
        assert!(clamped.height >= MIN_WINDOW_HEIGHT);
    }

    #[test]
    fn test_app_config_default_values() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.theme, ThemePreference::System);
        assert_eq!(cfg.locale, "en");
    }
}

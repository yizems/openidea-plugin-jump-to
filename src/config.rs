//! User settings: per-IDE executable path / menu visibility, and bridge preference.

use crate::apps::{App, DEFAULT_VISIBLE};
use openidea_plugin::host;
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
struct TargetRow {
    id: String,
    path: String,
    show: bool,
}

impl Default for TargetRow {
    fn default() -> Self {
        Self {
            id: String::new(),
            path: String::new(),
            show: true,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Config {
    overrides: HashMap<String, TargetRow>,
    pub bridge: String,
}

impl Config {
    pub fn load() -> Self {
        let mut overrides = HashMap::new();
        if let Some(json) = host::setting("targets")
            && let Ok(rows) = serde_json::from_str::<Vec<TargetRow>>(&json)
        {
            for row in rows {
                if !row.id.is_empty() {
                    overrides.insert(row.id.clone(), row);
                }
            }
        }
        let bridge = host::setting("bridge")
            .and_then(|json| serde_json::from_str::<String>(&json).ok())
            .unwrap_or_else(|| "auto".into());
        Self { overrides, bridge }
    }

    /// An absolute path entered by the user, or the default launcher name on PATH.
    pub fn executable(&self, app: &App) -> String {
        self.overrides
            .get(app.id)
            .map(|row| row.path.trim())
            .filter(|path| !path.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| app.default_exe.to_owned())
    }

    pub fn visible(&self, app: &App) -> bool {
        self.overrides
            .get(app.id)
            .map(|row| row.show)
            .unwrap_or_else(|| DEFAULT_VISIBLE.contains(&app.id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::app_by_id;

    #[test]
    fn defaults_match_the_desktop_feature() {
        let cfg = Config::default();
        let idea = app_by_id("idea").unwrap();
        let cursor = app_by_id("cursor").unwrap();
        assert!(cfg.visible(idea));
        assert!(!cfg.visible(cursor));
        assert_eq!(cfg.executable(idea), "idea");
    }

    #[test]
    fn rows_override_visibility_and_path() {
        let cfg = Config {
            overrides: HashMap::from([(
                "idea".into(),
                TargetRow {
                    id: "idea".into(),
                    path: "/opt/idea/bin/idea".into(),
                    show: false,
                },
            )]),
            bridge: "python3".into(),
        };
        let idea = app_by_id("idea").unwrap();
        assert!(!cfg.visible(idea));
        assert_eq!(cfg.executable(idea), "/opt/idea/bin/idea");
        assert_eq!(cfg.bridge, "python3");
    }

    #[test]
    fn parses_settings_json_shape() {
        let rows: Vec<TargetRow> =
            serde_json::from_str(r#"[{"id":"vscode","path":"C:\\Code.exe","show":true}]"#).unwrap();
        assert_eq!(rows[0].path, r"C:\Code.exe");
        assert!(rows[0].show);
    }
}

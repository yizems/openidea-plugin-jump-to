//! User settings: an ordered list of IDE rows (path / visibility) plus bridge.

use crate::apps::{self, App, DEFAULT_VISIBLE};
use openidea_plugin::host;
use serde::Deserialize;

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

#[derive(Clone, Debug)]
pub struct Config {
    rows: Vec<TargetRow>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            rows: Self::default_rows(),
        }
    }
}

impl Config {
    pub fn load() -> Self {
        host::setting("targets")
            .and_then(|json| serde_json::from_str::<Vec<TargetRow>>(&json).ok())
            .map(|rows| Self { rows })
            .unwrap_or_default()
    }

    fn default_rows() -> Vec<TargetRow> {
        apps::APPS
            .iter()
            .map(|app| TargetRow {
                id: app.id.into(),
                path: String::new(),
                show: DEFAULT_VISIBLE.contains(&app.id),
            })
            .collect()
    }

    /// An absolute path entered by the user, or the default launcher name on PATH.
    pub fn executable(&self, app: &App) -> String {
        self.rows
            .iter()
            .find(|row| row.id == app.id)
            .map(|row| row.path.trim())
            .filter(|path| !path.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| app.default_exe.to_owned())
    }

    /// Ids to show in the Jump To submenu, in the user's row order.
    pub fn visible_slots(&self) -> Vec<&str> {
        let mut seen = std::collections::BTreeSet::new();
        self.rows
            .iter()
            .filter(|row| {
                row.show && apps::app_by_id(&row.id).is_some() && seen.insert(row.id.as_str())
            })
            .map(|row| row.id.as_str())
            .collect()
    }
}

/// Which approved system interpreter runs the detached launch command.
pub fn bridge() -> String {
    host::setting("bridge")
        .and_then(|json| serde_json::from_str::<String>(&json).ok())
        .unwrap_or_else(|| "auto".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::app_by_id;
    use openidea_plugin::mock::MockHost;

    #[test]
    fn defaults_match_the_desktop_feature() {
        let _mock = MockHost::install();
        let cfg = Config::default();
        let idea = app_by_id("idea").unwrap();
        assert!(cfg.visible_slots().contains(&"idea"));
        assert!(!cfg.visible_slots().contains(&"cursor"));
        assert_eq!(cfg.executable(idea), "idea");
        assert_eq!(bridge(), "auto");
    }

    #[test]
    fn rows_control_order_visibility_and_path() {
        let cfg = Config {
            rows: vec![
                TargetRow {
                    id: "cursor".into(),
                    path: r"C:\Cursor\cursor.exe".into(),
                    show: true,
                },
                TargetRow {
                    id: "idea".into(),
                    path: "/opt/idea/bin/idea".into(),
                    show: false,
                },
            ],
        };
        assert_eq!(cfg.visible_slots(), ["cursor"]);
        assert_eq!(
            cfg.executable(app_by_id("cursor").unwrap()),
            r"C:\Cursor\cursor.exe"
        );
        assert_eq!(
            cfg.executable(app_by_id("idea").unwrap()),
            "/opt/idea/bin/idea"
        );
    }

    #[test]
    fn loads_targets_and_bridge_from_host() {
        let mock = MockHost::install();
        mock.set_setting(
            "targets",
            r#"[{"id":"codebuddy","path":"/opt/buddy/bin/code","show":true},{"id":"idea","path":"","show":false}]"#,
        );
        mock.set_setting("bridge", r#""python3""#);
        let cfg = Config::load();
        assert_eq!(cfg.visible_slots(), ["codebuddy"]);
        assert_eq!(
            cfg.executable(app_by_id("codebuddy").unwrap()),
            "/opt/buddy/bin/code"
        );
        assert_eq!(bridge(), "python3");
    }
}

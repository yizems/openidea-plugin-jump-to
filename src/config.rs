//! User settings: one flat `path` and `show` field per IDE, plus `bridge`.

use crate::apps::{App, DEFAULT_VISIBLE};
use openidea_plugin::host;

/// Which approved system interpreter runs the detached launch command.
pub fn bridge() -> String {
    host::setting("bridge")
        .and_then(|json| serde_json::from_str::<String>(&json).ok())
        .unwrap_or_else(|| "auto".into())
}

/// An absolute path entered by the user, or the default launcher name on PATH.
pub fn executable(app: &App) -> String {
    host::setting(&format!("{}.path", app.id))
        .and_then(|json| serde_json::from_str::<String>(&json).ok())
        .map(|path| path.trim().to_owned())
        .filter(|path| !path.is_empty())
        .unwrap_or_else(|| app.default_exe.to_owned())
}

pub fn visible(app: &App) -> bool {
    host::setting(&format!("{}.show", app.id))
        .and_then(|json| serde_json::from_str::<bool>(&json).ok())
        .unwrap_or_else(|| DEFAULT_VISIBLE.contains(&app.id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps;
    use openidea_plugin::mock::MockHost;

    #[test]
    fn defaults_match_the_desktop_feature() {
        let _mock = MockHost::install();
        let idea = apps::app_by_id("idea").unwrap();
        let cursor = apps::app_by_id("cursor").unwrap();
        assert!(visible(idea));
        assert!(!visible(cursor));
        assert_eq!(executable(idea), "idea");
        assert_eq!(bridge(), "auto");
    }

    #[test]
    fn flat_fields_override_path_visibility_and_bridge() {
        let mock = MockHost::install();
        mock.set_setting("idea.path", r#""/opt/idea/bin/idea""#);
        mock.set_setting("idea.show", "false");
        mock.set_setting("cursor.show", "true");
        mock.set_setting("bridge", r#""python3""#);
        let idea = apps::app_by_id("idea").unwrap();
        let cursor = apps::app_by_id("cursor").unwrap();
        assert_eq!(executable(idea), "/opt/idea/bin/idea");
        assert!(!visible(idea));
        assert!(visible(cursor));
        assert_eq!(bridge(), "python3");
    }

    #[test]
    fn blank_path_falls_back_to_default_launcher() {
        let mock = MockHost::install();
        mock.set_setting("idea.path", r#""  ""#);
        assert_eq!(executable(apps::app_by_id("idea").unwrap()), "idea");
    }
}

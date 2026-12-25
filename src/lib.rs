//! Jump To: open the current project and file at the same line in another IDE.
//!
//! The IDE list, menu contributions and settings page are declarative; the
//! code only builds command-line arguments and hands them to one approved
//! system interpreter as a detached launch command.

mod apps;
mod bridge;
mod config;

use apps::App;
use bridge::{Interpreter, detect, launch};
use config::{Config, bridge};
use openidea_plugin::host::{Child, TextEditor};
use openidea_plugin::{
    Context, ContextValue, Error, Event, Invocation, Plugin, host, register_plugin,
};

#[derive(Default)]
struct JumpTo {
    interpreter: Option<Interpreter>,
    /// Kept alive so the host does not kill an interpreter before it detaches
    /// its IDE; capped below the host's 8-process limit.
    children: Vec<Child>,
}

/// Menu commands are `slot-<N>-<app-id>`; everything else is a plain command id.
fn app_id_for_command(id: &str) -> &str {
    id.strip_prefix("slot-")
        .and_then(|rest| rest.split_once('-'))
        .map(|(_, app_id)| app_id)
        .unwrap_or(id)
}

/// The cursor's 0-based line and UTF-16 column from the focused editor.
fn cursor(editor: &TextEditor) -> Result<(u32, u32), Error> {
    let start = editor.selections()?.first().map(|r| r.start);
    Ok(start.map_or((0, 0), |p| (p.line, p.character)))
}

impl JumpTo {
    /// Publishes the ordered visible IDEs as `slot-N` context keys. The menu
    /// contributions test `plugin.jump-to.slot-N == '<id>'`, so both the order
    /// and the visibility of the Jump To submenu follow the settings list.
    fn sync_contexts(&mut self) -> Result<(), Error> {
        let cfg = Config::load();
        let slots = cfg.visible_slots();
        for (index, id) in slots.iter().enumerate() {
            host::set_context(
                &format!("slot-{}", index + 1),
                ContextValue::Text((*id).to_owned()),
            )?;
        }
        for n in slots.len() + 1..=apps::APPS.len() {
            host::remove_context(&format!("slot-{n}"));
        }
        Ok(())
    }

    fn open_app(&mut self, app: &App, ctx: &Invocation) -> Result<Option<String>, Error> {
        let editor = ctx.editor().ok_or("no focused editor")?;
        let path = editor.path();
        let project = ctx.project().ok_or("no project is open")?;
        let folder = project.root()?;
        let (line, column) = cursor(&editor)?;

        let cfg = Config::load();
        let exe = cfg.executable(app);
        let args = apps::jump_args(app.family, &folder, &path, line, column);
        let interpreter = match self.interpreter {
            Some(found) => found,
            None => match detect(&bridge()) {
                Ok(found) => found,
                Err(err) => {
                    let _ = host::open_permissions();
                    return Err(err);
                }
            },
        };
        let child = match launch(interpreter, &exe, &args) {
            Ok(child) => child,
            Err(err) => {
                self.interpreter = None;
                return Err(err);
            }
        };
        self.interpreter = Some(interpreter);
        if self.children.len() >= 7 {
            self.children.remove(0);
        }
        self.children.push(child);
        Ok(Some(format!("{}: {}", app.name, path)))
    }
}

impl Plugin for JumpTo {
    fn activate(&mut self, _ctx: &Context) -> Result<(), Error> {
        self.sync_contexts()
    }

    fn handle_events(&mut self, events: &[Event], _ctx: &Invocation) {
        if events
            .iter()
            .any(|e| matches!(e, Event::Other { kind, .. } if kind == "settings-changed"))
        {
            self.interpreter = None;
            let _ = self.sync_contexts();
        }
    }

    fn run_command(
        &mut self,
        id: &str,
        ctx: &Invocation,
        _arg: Option<&str>,
    ) -> Result<Option<String>, Error> {
        match id {
            "open-settings" => host::open_settings(None).map(|()| None),
            "open-permissions" => host::open_permissions().map(|()| None),
            other => match apps::app_by_id(app_id_for_command(other)) {
                Some(app) => self.open_app(app, ctx),
                None => Err(Error::NotFound(format!("command {other}"))),
            },
        }
    }
}

register_plugin!(JumpTo);

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;

    #[test]
    fn slot_commands_resolve_to_app_ids() {
        assert_eq!(app_id_for_command("slot-1-idea"), "idea");
        assert_eq!(
            app_id_for_command("slot-18-android-studio"),
            "android-studio"
        );
        assert_eq!(app_id_for_command("slot-12-data-spell"), "data-spell");
        assert_eq!(app_id_for_command("open-settings"), "open-settings");
    }

    #[test]
    fn menu_slots_follow_settings_order_and_visibility() {
        let mock = MockHost::install();
        mock.set_setting(
            "targets",
            r#"[{"id":"codebuddy","path":"","show":true},{"id":"idea","path":"","show":false},{"id":"cursor","path":"","show":true}]"#,
        );
        let mut plugin = JumpTo::default();
        plugin.sync_contexts().unwrap();
        let keys = mock.context_keys();
        assert_eq!(
            keys.get("slot-1"),
            Some(&ContextValue::Text("codebuddy".into()))
        );
        assert_eq!(
            keys.get("slot-2"),
            Some(&ContextValue::Text("cursor".into()))
        );
        assert!(!keys.contains_key("slot-3"));

        mock.set_setting("targets", r#"[{"id":"idea","path":"","show":true}]"#);
        plugin.sync_contexts().unwrap();
        let keys = mock.context_keys();
        assert_eq!(keys.get("slot-1"), Some(&ContextValue::Text("idea".into())));
        assert!(!keys.contains_key("slot-2"));
    }

    #[test]
    fn cursor_reads_line_and_column_from_the_selection() {
        let mock = MockHost::install();
        mock.open_editor("/proj/a.rs", "rust", "fn main() {}", &[(41, 7, 41, 7)]);
        let ctx = mock.invocation();
        assert_eq!(cursor(&ctx.editor().unwrap()).unwrap(), (41, 7));

        mock.open_editor("/proj/a.rs", "rust", "fn main() {}", &[]);
        assert_eq!(cursor(&ctx.editor().unwrap()).unwrap(), (0, 0));
    }
}

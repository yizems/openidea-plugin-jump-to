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
use config::Config;
use openidea_plugin::host::Child;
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

impl JumpTo {
    fn sync_contexts(&mut self) -> Result<(), Error> {
        let cfg = Config::load();
        for app in apps::APPS {
            host::set_context(
                &format!("show-{}", app.id),
                ContextValue::Flag(cfg.visible(app)),
            )?;
        }
        Ok(())
    }

    fn open_app(&mut self, app: &App, ctx: &Invocation) -> Result<Option<String>, Error> {
        let editor = ctx.editor().ok_or("no focused editor")?;
        let path = editor.path();
        let project = ctx.project().ok_or("no project is open")?;
        let folder = project.root()?;
        let line = editor
            .selections()?
            .first()
            .map(|r| r.start.line)
            .unwrap_or(0);

        let cfg = Config::load();
        let exe = cfg.executable(app);
        let args = apps::jump_args(app.family, &folder, &path, line);
        let interpreter = match self.interpreter {
            Some(found) => found,
            None => match detect(&cfg.bridge) {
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
            other => match apps::app_by_id(other) {
                Some(app) => self.open_app(app, ctx),
                None => Err(Error::NotFound(format!("command {other}"))),
            },
        }
    }
}

register_plugin!(JumpTo);

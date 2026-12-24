//! Detached launch through an approved system interpreter.
//!
//! No bridge script is shipped or generated: the plugin passes one short
//! command directly to `process:python3`, `process:sh`, or `process:cmd`, which
//! the user approved in Settings › Plugins. The interpreter detaches the target
//! IDE and exits immediately, so the IDE outlives the plugin call and is never
//! killed by the host's process-tree cleanup.

use openidea_plugin::host::{Child, Command};
use openidea_plugin::{Error, host};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interpreter {
    Python3,
    Sh,
    Cmd,
}

impl Interpreter {
    pub const ALL: [Self; 3] = [Self::Python3, Self::Sh, Self::Cmd];

    pub fn program(self) -> &'static str {
        match self {
            Self::Python3 => "python3",
            Self::Sh => "sh",
            Self::Cmd => "cmd",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        match name {
            "python3" => Some(Self::Python3),
            "sh" => Some(Self::Sh),
            "cmd" => Some(Self::Cmd),
            _ => None,
        }
    }
}

/// One line of Python standard library: start the target in a new session and
/// return immediately. Windows uses `DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP`.
const PY_DETACH: &str = concat!(
    "import os,subprocess,sys; ",
    "kw={'start_new_session':True} if os.name!='nt' else {'creationflags':8|512}; ",
    "subprocess.Popen(sys.argv[1:],stdin=subprocess.DEVNULL,",
    "stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,**kw)"
);

/// Finds an approved interpreter. `preference` is the `bridge` setting
/// (`auto` tries python3 → sh → cmd). Probes are bounded to 200 ms each so a
/// slow interpreter cannot consume the plugin's 5 s command budget; a probe
/// still running at the deadline counts as available (approved and spawned).
pub fn detect(preference: &str) -> Result<Interpreter, Error> {
    let order: Vec<Interpreter> = if let Some(specific) = Interpreter::from_name(preference) {
        vec![specific]
    } else {
        Interpreter::ALL.to_vec()
    };
    for candidate in order {
        let probe: Vec<String> = match candidate {
            Interpreter::Python3 => vec!["-c".into(), String::new()],
            // macOS has no `setsid`; probe the real launch command so `sh` is
            // skipped there instead of failing on every Jump To invocation.
            Interpreter::Sh => vec![
                "-c".into(),
                "setsid true </dev/null >/dev/null 2>&1 &".into(),
            ],
            Interpreter::Cmd => vec!["/c".into(), "exit".into(), "0".into()],
        };
        let cmd = Command::new(candidate.program()).args(probe);
        if let Ok(child) = host::start(&cmd, None)
            && let Ok(chunk) = child.wait(200)
            && matches!(chunk.status, Some(0) | None)
        {
            return Ok(candidate);
        }
    }
    Err(Error::Failed(
        "no bridge interpreter granted: approve process:python3, process:sh or process:cmd in Settings › Plugins"
            .into(),
    ))
}

/// Launches `exe` with `args` detached from the host's process tree and returns
/// the child handle, which the caller must keep alive until the next launch.
///
/// `host::start` returns as soon as the interpreter is spawned instead of
/// waiting for its pipes to close (which can take longer than the plugin's 5 s
/// call deadline when a launcher is slow). A short `child_wait` still surfaces
/// immediate failures such as a missing IDE executable.
pub fn launch(interpreter: Interpreter, exe: &str, args: &[String]) -> Result<Child, Error> {
    let cmd = Command::new(interpreter.program()).args(bridge_args(interpreter, exe, args));
    let child = host::start(&cmd, None)?;
    let chunk = child.wait(300)?;
    match chunk.status {
        Some(0) | None => Ok(child),
        Some(code) => Err(Error::Failed(format!(
            "{} failed with status {code}: {}",
            interpreter.program(),
            chunk.stderr.trim()
        ))),
    }
}

fn bridge_args(interpreter: Interpreter, exe: &str, args: &[String]) -> Vec<String> {
    let exe = native_arg(exe);
    let args: Vec<String> = args.iter().map(|a| native_arg(a)).collect();
    let mut argv = Vec::with_capacity(args.len() + 4);
    match interpreter {
        Interpreter::Python3 => {
            argv.extend(["-c".into(), PY_DETACH.into(), exe]);
            argv.extend(args);
        }
        Interpreter::Sh => {
            let mut cmd = format!("setsid {}", shell_quote(&exe));
            for arg in &args {
                cmd.push(' ');
                cmd.push_str(&shell_quote(arg));
            }
            cmd.push_str(" </dev/null >/dev/null 2>&1 &");
            argv.extend(["-c".into(), cmd]);
        }
        Interpreter::Cmd => {
            // `/b` runs the target in the hidden console of `cmd /c` (the host
            // spawns it with CREATE_NO_WINDOW) instead of opening a new console
            // window for `.cmd` / `.bat` launchers. `start` still returns at
            // once, so the IDE outlives the short-lived `cmd` process.
            argv.extend(["/c".into(), "start".into(), String::new(), "/b".into(), exe]);
            argv.extend(args);
        }
    }
    argv
}

/// IPC paths arrive with `/` separators on every OS, but JetBrains' Windows
/// launcher rejects `F:/dir` as an invalid directory. Safe on POSIX too: no
/// POSIX path starts with `<letter>:/`.
fn native_arg(arg: &str) -> String {
    let b = arg.as_bytes();
    if b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'/' {
        arg.replace('/', "\\")
    } else {
        arg.to_owned()
    }
}

fn shell_quote(s: &str) -> String {
    if !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-./:=@".contains(&b))
    {
        s.to_owned()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python3_uses_one_line_detach() {
        let args = vec!["/proj".into(), "--line".into(), "42".into()];
        let argv = bridge_args(Interpreter::Python3, "idea", &args);
        assert_eq!(argv[0], "-c");
        assert!(argv[1].contains("start_new_session"));
        assert_eq!(argv[2], "idea");
        assert_eq!(&argv[3..], args.as_slice());
    }

    #[test]
    fn sh_uses_setsid_and_quotes_spaces() {
        let argv = bridge_args(Interpreter::Sh, "/opt/My IDE/idea", &["/my proj".into()]);
        assert_eq!(argv[0], "-c");
        assert_eq!(
            argv[1],
            "setsid '/opt/My IDE/idea' '/my proj' </dev/null >/dev/null 2>&1 &"
        );
    }

    #[test]
    fn cmd_uses_start_without_new_window() {
        let argv = bridge_args(Interpreter::Cmd, "Code.exe", &["/proj".into()]);
        assert_eq!(argv, ["/c", "start", "", "/b", "Code.exe", "/proj"]);
    }

    #[test]
    fn windows_drive_paths_get_native_separators() {
        assert_eq!(
            native_arg("F:/projects/openidea/AGENTS.md"),
            r"F:\projects\openidea\AGENTS.md"
        );
        assert_eq!(native_arg("--line"), "--line");
    }

    #[test]
    fn shell_quote_escapes_single_quotes() {
        assert_eq!(shell_quote("plain"), "plain");
        assert_eq!(shell_quote("it's"), "'it'\\''s'");
    }

    #[test]
    fn detect_and_launch_use_non_blocking_start() {
        use openidea_plugin::mock::MockHost;

        let mock = MockHost::install().with_capabilities(&["process:python3"]);
        assert_eq!(detect("auto").unwrap(), Interpreter::Python3);
        let child = launch(Interpreter::Python3, "idea", &["/proj".into()]).unwrap();
        assert_eq!(child.wait(0).unwrap().status, Some(0));
        assert!(
            detect("sh").is_err(),
            "unapproved interpreter must not be selected"
        );
        drop(child);
        drop(mock);
    }
}

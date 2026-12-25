//! The external IDEs Jump To can launch, and the arguments each family expects.

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Family {
    JetBrains,
    VsCode,
}

pub struct App {
    pub id: &'static str,
    pub name: &'static str,
    pub family: Family,
    /// Default launcher name resolved on PATH; overridden by the `path` setting.
    pub default_exe: &'static str,
}

const fn jb(id: &'static str, name: &'static str, exe: &'static str) -> App {
    App {
        id,
        name,
        family: Family::JetBrains,
        default_exe: exe,
    }
}

const fn vs(id: &'static str, name: &'static str, exe: &'static str) -> App {
    App {
        id,
        name,
        family: Family::VsCode,
        default_exe: exe,
    }
}

/// JetBrains launchers first, then the VS Code family. Order is the menu order.
pub const APPS: &[App] = &[
    jb("idea", "IntelliJ IDEA", "idea"),
    jb("pycharm", "PyCharm", "pycharm"),
    jb("webstorm", "WebStorm", "webstorm"),
    jb("goland", "GoLand", "goland"),
    jb("clion", "CLion", "clion"),
    jb("rider", "Rider", "rider"),
    jb("rubymine", "RubyMine", "rubymine"),
    jb("phpstorm", "PhpStorm", "phpstorm"),
    jb("datagrip", "DataGrip", "datagrip"),
    jb("rustrover", "RustRover", "rustrover"),
    jb("android-studio", "Android Studio", "studio"),
    jb("data-spell", "DataSpell", "dataspell"),
    jb("aqua", "Aqua", "aqua"),
    jb("appcode", "AppCode", "appcode"),
    vs("vscode", "Visual Studio Code", "code"),
    vs("cursor", "Cursor", "cursor"),
    vs("vscodium", "VSCodium", "codium"),
    vs("codebuddy", "CodeBuddy", "buddycn"),
];

/// Shown by default when no setting exists: the mainstream IDEs.
pub const DEFAULT_VISIBLE: &[&str] = &[
    "idea",
    "pycharm",
    "webstorm",
    "goland",
    "clion",
    "rustrover",
    "vscode",
    "codebuddy",
];

pub fn app_by_id(id: &str) -> Option<&'static App> {
    APPS.iter().find(|a| a.id == id)
}

/// Command-line arguments that open `folder` as the project and focus `file`
/// at the cursor's `line` and `column` (both 0-based, like IPC positions):
///   JetBrains: <folder> --line <line> --column <column> <file>
///   VS Code:   <folder> --goto <file>:<line>:<column>
///
/// JetBrains' `--line` is 1-based, while its `--column` is passed unchanged to
/// a 0-based `OpenFileDescriptor`, so the column stays 0-based. VS Code's
/// `--goto` takes both line and column as 1-based.
pub fn jump_args(family: Family, folder: &str, file: &str, line: u32, column: u32) -> Vec<String> {
    let at = line.saturating_add(1).max(1);
    match family {
        Family::JetBrains => vec![
            folder.to_owned(),
            "--line".into(),
            at.to_string(),
            "--column".into(),
            column.to_string(),
            file.to_owned(),
        ],
        Family::VsCode => vec![
            folder.to_owned(),
            "--goto".into(),
            format!("{file}:{at}:{}", column.saturating_add(1)),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_app_has_a_unique_id_and_default_exe() {
        let mut ids = std::collections::BTreeSet::new();
        for app in APPS {
            assert!(ids.insert(app.id), "duplicate app id {}", app.id);
            assert!(
                !app.default_exe.is_empty(),
                "empty default exe for {}",
                app.id
            );
        }
    }

    #[test]
    fn jetbrains_args_use_line_and_column() {
        assert_eq!(
            jump_args(Family::JetBrains, "/proj", "/proj/a.rs", 41, 7),
            ["/proj", "--line", "42", "--column", "7", "/proj/a.rs"]
        );
    }

    #[test]
    fn vscode_args_use_goto() {
        assert_eq!(
            jump_args(Family::VsCode, "/proj", "/proj/a.rs", 41, 7),
            ["/proj", "--goto", "/proj/a.rs:42:8"]
        );
    }
}

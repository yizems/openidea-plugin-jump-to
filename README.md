# Jump To — OpenIDEA 插件

从编辑器右键菜单「Jump To」把当前项目与文件（同一行）在另一个 IDE 中打开，覆盖 14 个 JetBrains IDE 与 VS Code / Cursor / VSCodium / CodeBuddy。

这是 `me` 分支中 `src-tauri/src/commands/jump_to.rs` + `src/features/jumpTo/` 的插件化实现。插件不依赖任何桌面命令、不修改 IDE 源码，也不附带或生成任何桥接脚本、桥接二进制。

<img width="1766" height="1622" alt="image" src="https://github.com/user-attachments/assets/5131cf11-f860-492c-a25a-935c3e44eb11" />
<img width="1524" height="1466" alt="image" src="https://github.com/user-attachments/assets/4c044e78-ec62-4814-9045-2d627eae455a" />


## 为什么这样设计

OpenIDEA 的插件沙箱只允许启动 `process:<program>` 声明、且用户批准并记录内容 hash 的程序（见 `crates/ide-extension/src/ledger.rs`）。如果为 18 个 IDE 各声明一个 `process:` 能力，就需要 18 次高危授权，IDE 升级或 Toolbox 脚本更新还会导致 hash 校验失败。

这里直接批准一个**系统自带的解释器**即可：`process:python3`、`process:sh` 或 `process:cmd`。插件不写桥接脚本，只把一条最短命令交给解释器，由解释器自行分离启动外部 IDE 并立即退出。IDE 路径、行号和参数都通过 `args` 传入，不涉及任何被 pin 的文件，因此**永不触发 hash 重批准**。

宿主用 `own_group`（Unix `process_group(0)`，Windows `taskkill /T /F`）并在超时/取消时 `kill_tree`（`crates/ide-core/src/process.rs`）。因此启动必须让目标脱离宿主的进程组/进程树，不能只写 `nohup ... &`（`nohup` 只忽略 SIGHUP，子进程仍会被 `kill(-pgid, SIGKILL)` 一起杀掉）。三个解释器各自直接用自身能力完成：

| 解释器 | 平台 | 直接传给解释器的命令 |
| --- | --- | --- |
| `python3` | macOS / Linux / 有 Python 的 Windows | `python3 -c "…subprocess.Popen(sys.argv[1:], start_new_session=True…)" <exe> <args…>`；Windows 用 `DETACHED_PROCESS \| CREATE_NEW_PROCESS_GROUP` |
| `sh` | Linux | `sh -c "setsid <exe> <args…> </dev/null >/dev/null 2>&1 &"` |
| `cmd` | 无 Python 的 Windows | `cmd /c start "" /b <exe> <args…>`（在宿主以 `CREATE_NO_WINDOW` 创建的隐藏控制台中启动，不弹出新窗口） |

> macOS 没有 `setsid` 命令，因此 macOS 请批准 `process:python3`，不要用 `process:sh`。
>
> `process:` 授权按插件隔离，记录在 `<data_dir>/plugins/grants.json`；批准 `process:python3` 不会给其他插件任何权限，但等价于授予本插件「可运行任意命令」的高危权限。

## 安装与授权

当前版本：`0.1.4`（要求 OpenIDEA 插件 API `^1.26`）。

1. 从 [Releases](https://github.com/yizems/openidea-plugin-jump-to/releases/latest) 下载 `jump-to-0.1.4.oiplugin`，在 OpenIDEA 的 `Settings › Plugins` 点击 `Install from Disk` 选择该文件安装。
2. 从源码构建：`openidea-plugin build`（需要 `wasm32-wasip2` target）；或 `cargo build --release --target wasm32-wasip2` 后把 `plugin.wasm` 放到 `dist/plugin.wasm`。开发时可用 `openidea-plugin link` 后点 Reload 加载目录。
3. 首次安装时批准一个解释器：
   - **macOS**：`process:python3`（系统自带 `/usr/bin/python3`）。
   - **Linux**：`process:python3` 或 `process:sh`（任选其一）。
   - **Windows**：有 Python 时 `process:python3`；没有 Python 时 `process:cmd`。
   - 不确定时全部批准也无妨，插件按 `bridge` 设置自动选择可用的一项。

授权页提示 `Run python3 — equivalent to running arbitrary code on this machine` 属于预期：这就是桥接需要的权限。插件内也提供 `Jump To: Open Permissions` 命令直达权限页。

## 配置

Settings › Tools › Jump To（`engines.openidea = "^1.26"` 的 `group = "tools"`）：

- **Bridge interpreter**：`auto`（默认，依次尝试 `python3` → `sh` → `cmd`），或固定一个解释器。
- **Editors**：以列表形式预填全部 18 个 IDE，每行包含：
  - `Editor`：IDE 的 id（18 个枚举值）。
  - `Executable path`：留空时使用内置默认启动器名（在 `PATH` 中查找）；填绝对路径则直接运行该路径。
  - `Show in menu`：是否在右键子菜单中显示。

用行右侧的上下箭头调整顺序、取消勾选隐藏 IDE；**右键「Jump To」子菜单的顺序与显隐与此列表实时一致**（插件把可见行按序写入 `plugin.jump-to.slot-1..18` 上下文键，菜单项用 `when` 绑定槽位）。默认显示 8 个主流 IDE：`idea`、`pycharm`、`webstorm`、`goland`、`clion`、`rustrover`、`vscode`、`codebuddy`。

### 命令行参数与可执行文件

从编辑器选区读取光标行列（均为 0-based），按目标 IDE 的参数基数转换，使跳转后光标落在同一行同一列：

- JetBrains：`<folder> --line <line+1> --column <column> <file>`（`--line` 为 1-based，IDEA 的 `--column` 直接作为 0-based 列使用）
- VS Code 家族（含 CodeBuddy）：`<folder> --goto <file>:<line+1>:<column+1>`（行、列均为 1-based）

留空 `Executable path` 时，插件使用简短的 PATH 启动器名（`idea`、`pycharm`、`code`、`cursor`、`codium`、`buddycn` 等）。CodeBuddy CN 桌面版基于 VS Code 内核，默认名 `buddycn`；若 `buddycn` 不在 `PATH` 中，可在设置里填其应用内 CLI 的绝对路径，例如 macOS 的 `/Applications/CodeBuddy CN.app/Contents/Resources/app/bin/code`。其他 IDE 不在 `PATH` 时同理（例如 Windows 上 JetBrains 的 `idea64.exe`、macOS 上 Toolbox 脚本目录未导出）。IPC 传来的绝对路径使用 `/` 分隔符，插件会在传参前把 `X:/...` 还原为 `X:\...`，避免 JetBrains 的 Windows 启动器拒绝该目录。

## 与原桌面实现的对照

| 原实现（`me` 分支） | 本插件 |
| --- | --- |
| `src-tauri/src/commands/jump_to.rs` 的 `jump_to_open` + 平台安装位置探测 | `src/bridge.rs`：系统解释器的一行分离启动命令 |
| `src/platform/jumpTo.ts` 的 17 个 IDE 与参数生成（本插件新增 CodeBuddy） | `src/apps.rs` |
| `src/features/jumpTo/SettingsPage.tsx` | Settings › Tools › Jump To（`settings.json`） |
| `src/features/jumpTo/index.ts` 右键子菜单 | `[[contributes.menus]]` 的 `editor.context` + `submenu = "Jump To"` |
| `src/ui/Menu.tsx` 的 `MenuItem.id` 改动 | 不需要：每个 IDE 是独立命令 |
| `src/bindings.ts` 的 `jumpToOpen` | 不需要 |

另外，`src/features/viewers/markdown/numbering.ts`（Number Headings）也可以独立插件化，与本插件无关。

## 构建说明

`Cargo.toml` 当前通过相对路径依赖本仓库的 SDK：

```toml
openidea-plugin = { path = "../openidea/sdk/rust/openidea-plugin" }
```

若要把插件独立发布，改成对应版本的 git 依赖（与 IDE 的 `wit/plugin.wit` 版本一致，当前是 `1.26`）：

```toml
openidea-plugin = { git = "https://github.com/l0ng-ai/openidea.git", tag = "vX.Y.Z" }
```

# Jump To 插件发版流程

用户说「发布新版本」时，按以下顺序完成全部步骤。

## 1. 升级版本

假设新版本为 `X.Y.Z`（当前为 `0.1.4`）：

- `Cargo.toml`：`[package].version`
- `plugin.toml`：顶层 `version`（`README.md` 中的 `当前版本` 与安装命令里的 `jump-to-X.Y.Z.oiplugin`）

`Cargo.lock` 由 `cargo build` 自动更新，无需手改。

## 2. 校验与构建

```bash
cargo fmt --check
cargo test
cargo build --release --target wasm32-wasip2
cp target/wasm32-wasip2/release/openidea_plugin_jump_to.wasm dist/plugin.wasm
```

## 3. 打包插件

`dist/` 与 `*.oiplugin` 在 `.gitignore` 中，只作为本地产物与发布附件。用 Python 生成 `jump-to-X.Y.Z.oiplugin`，保持与既有包一致的 5 个条目和固定时间戳 `1980-01-01 00:00:00`：

```python
import zipfile
files = ["README.md", "dist/plugin.wasm", "locales/zh-CN.json", "plugin.toml", "settings.json"]
with zipfile.ZipFile("jump-to-X.Y.Z.oiplugin", "w", zipfile.ZIP_DEFLATED) as z:
    for name in files:
        info = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
        info.compress_type = zipfile.ZIP_DEFLATED
        info.external_attr = 0o644 << 16
        z.writestr(info, open(name, "rb").read())
```

## 4. 提交与推送

按仓库习惯分两个提交（代码改动与版本升级分开；若没有待提交的代码改动则只做发布提交）：

```bash
git add <修复涉及的源码与文档>
git commit -m "<改动说明>"
git add Cargo.toml Cargo.lock plugin.toml README.md
git commit -m "Release vX.Y.Z"
git push origin main
```

macOS 上推送和 `gh` 走代理 `http://127.0.0.1:7890`：`HTTPS_PROXY=http://127.0.0.1:7890 HTTP_PROXY=http://127.0.0.1:7890 git push origin main`。

## 5. 创建 GitHub Release

标题沿用 `Jump To vX.Y.Z`，标签 `vX.Y.Z`，release notes 用中文写「修复内容 + 安装说明」，附件为 `jump-to-X.Y.Z.oiplugin`：

```bash
HTTPS_PROXY=http://127.0.0.1:7890 HTTP_PROXY=http://127.0.0.1:7890 \
  gh release create vX.Y.Z --title "Jump To vX.Y.Z" --notes "<中文说明>" jump-to-X.Y.Z.oiplugin
```


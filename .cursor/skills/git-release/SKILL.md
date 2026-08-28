---
name: git-release
description: CS 对局 HUD 的主程序与 Game Bar Widget 发布流程，覆盖双版本、质量门禁、独立构建、两个 Lunaris 项目、Git 提交与推送、双附件 GitHub Release 和断点续跑。用于用户要求发版、release、publish、GitHub Release、Lunaris、版本发布或继续发布时；发布说明必须使用中文。
---

# CS 对局 HUD 发版

## 发布契约

| 项目 | 主程序 | Game Bar Widget |
| --- | --- | --- |
| 版本真源 | `package.json` | `gamebar-widget/widget-version.json` |
| 版本命令 | `version:*` | `widget:version:*` |
| 本地产物 | `release/cs-match-hud.exe` | `release/gamebar-widget/CSMatchHudGameBarWidget-A.B.C.zip` |
| Lunaris project | `cs-match-hud` | `cs-match-hud-widget` |
| 更新通道 | `latest.json`（随 exe 上传） | `latest.json`（随 zip 上传，独立版本） |
| GitHub tag | `vX.Y.Z` | 随主程序 Release，不单独建 tag |

仓库为 `qianjiachun/cs-match-hud`。主程序和 Widget 版本相互独立，但每个 GitHub Release 必须同时附带当前 EXE 与当前 Widget ZIP。

自动更新检测并行读取 GitHub Releases API 与对应 CDN `latest.json`。主程序 exe 与 Widget zip 仍从各自 Lunaris 项目下载。`release:lunaris` / `release:widget` 会同时上传二进制与清单，日常发版无需额外操作。

## 版本门禁

- 新发版必须由用户同时明确主程序版本 `X.Y.Z` 和 Widget 版本 `A.B.C`。Widget 没有代码变化时也必须明确沿用的当前版本；不得猜测或自动递增。
- 推荐请求：`@git-release 主程序 v1.1.0，Widget v1.0.0`。
- 缺少任一版本时，在运行 `version:set`、`release:status`、构建或远程发布前停止并请用户补充。
- 用户明确说“继续发版”“重试发版”时属于断点续跑，可读取当前两个版本和状态，不要求重复版本号。
- 用户明确要求发布即授权执行该版本所需的版本修改、构建、Lunaris 上传、提交、推送和 GitHub Release；若用户限制其中某一步，以用户限制为准。

## 安全规则

- 不提交 `.env`、密钥、token、PFX/CER 证书、`release/`、构建目录或缓存。
- 不移动既有 tag，不 force push，不跳过 hooks，不覆盖用户无关修改。
- 远程操作前确认 `gh` 登录状态、`LUNARIS_API_KEY` 和 Widget 构建/签名环境可用；不要输出凭据。
- Widget 上传脚本会验证签名契约、时间戳和 ZIP 哈希；验证失败必须中止发布。

## 命令边界

- `npm run build`：只构建并复制主程序 EXE，不上传、不构建 Widget。
- `npm run build:release`：只构建主程序 EXE，并上传到主程序 Lunaris 项目。
- `npm run release:lunaris`：复用现有 EXE，上传主程序 exe 与 `latest.json`，不重新构建。
- `npm run build:widget`：单独构建并打包 Widget ZIP，不上传主程序。
- `npm run widget:ensure-zip`：Widget 未变化时确保当前版本 ZIP 存在；不能替代有源码变化时的 `build:widget`。
- `npm run release:widget`：验证并上传现有 Widget ZIP 与 Widget `latest.json` 到 Widget Lunaris 项目。
- `npm run release:status`：读取当前两个版本，检查发布进度并返回 `nextStep`（含两份 `latest.json`）。

README 使用固定 latest 下载地址。发版时只检查链接是否仍指向本仓库和 `cs-match-hud` Lunaris 项目；链接正确时不要为发版制造无意义的 README 改动。

## 新发布流程

1. 规范化用户给出的主程序和 Widget 版本，检查分支、远程、工作区、最近提交、tags 和现有 Release。
2. 识别 Widget 源码、清单、签名契约或打包脚本自上次发布以来是否变化，以决定使用 `build:widget` 还是 `widget:ensure-zip`。
3. 执行版本设置与校验：

```powershell
npm run version:set X.Y.Z
npm run version:verify
npm run widget:version:set A.B.C
npm run widget:version:verify
```

4. 执行 `npm run release:status`，从真实 `nextStep` 开始推进，跳过已完成步骤。
5. 在第一次构建或远程上传前执行质量门禁：

```powershell
npm run audit:boundaries
npm exec vue-tsc -- --noEmit
npm test
npm run build:frontend
cargo test --manifest-path src-tauri/Cargo.toml
cargo check --manifest-path src-tauri/Cargo.toml
```

6. 按状态依次完成主程序构建与 Lunaris、Widget ZIP 与 Lunaris、发布提交、推送和 GitHub Release。
7. 最后再次执行 `npm run release:status`，必须得到 `nextStep: "done"`。

## 断点续跑

继续发布时先运行：

```powershell
npm run release:status
```

严格按返回的 `nextStep` 执行：

| `nextStep` | 操作 |
| --- | --- |
| `version` | 使用已确认版本执行 `version:set` 和 `version:verify` |
| `widget-version` | 使用已确认版本执行 `widget:version:set` 和 `widget:version:verify` |
| `build` | 确认质量门禁通过后执行 `npm run build:release` |
| `widget-ensure` | Widget 有变更时执行 `build:widget`，否则执行 `widget:ensure-zip` |
| `lunaris` | 只执行 `npm run release:lunaris`，不得重新构建。上传前若有中文发布说明，写入 `release/notes.md`（不提交），供主程序 `latest.json` 与 GitHub Release 复用。 |
| `widget-lunaris` | 只执行 `npm run release:widget`，不得重建主程序。会同时上传 Widget zip 与 Widget `latest.json`。 |
| `commit` | 按 `git-commit` skill 创建 `release: vX.Y.Z` 提交 |
| `push` | 推送当前发布提交及 tag 所需历史 |
| `github-release` | 创建或补齐 Release，附 EXE 和当前 Widget ZIP |
| `done` | 停止操作并报告发布完成 |

已完成步骤不得重跑。主程序只缺 CDN 时只运行 `release:lunaris`；Widget 只缺 CDN 时只运行 `release:widget`。不要因为一条发布链失败而重建另一条已验证产物。

## 提交与 GitHub Release

- 发布提交只暂存版本配置、源码和确有必要的文档变更，不暂存 `release/`、证书或密钥。
- 提交标题使用 `release: vX.Y.Z`。
- GitHub Release tag 和标题使用主程序版本 `vX.Y.Z`，必须同时附带：

```text
release/cs-match-hud.exe
release/gamebar-widget/CSMatchHudGameBarWidget-A.B.C.zip
```

- 若 Release 已存在但附件不完整，上传或替换正确附件，不重建 tag。
- Release notes 使用中文，只描述用户可感知的 HUD 功能、修复和体验变化，例如 HUD 工作台、急停数据、悬浮 HUD、显示模式或 Game Bar 小组件。优先复用 `release/notes.md`。
- 排除调试工具、Mock、日志增强、内部重构、脚本、skill、`.cursor` 配置和其他纯开发内容。
- 发布后校验 GitHub 两个附件、两个 Lunaris 项目版本与 SHA-256、两份 `latest.json`，并再次检查 `release:status`。

任一步骤失败时停止后续步骤，保留当前产物和状态，报告失败位置与可重试的 `nextStep`，不要从头重跑。

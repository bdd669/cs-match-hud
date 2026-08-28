# Game Bar 小组件（CS 对局 HUD）

独立于主程序的 UWP Xbox Game Bar Widget，通过本机 HTTP 接口读取急停评估、开枪稳定、压枪轨迹与空中加速同步率快照。

## 用户安装（推荐）

在 CS 对局 HUD主程序中打开「HUD 工作台」→「急停 HUD」→「设置」→「Game Bar 全屏 HUD」，点击 **安装 CS 对局 HUD小组件**。主程序会自动下载、校验并请求一次 UAC 完成安装。

这是固定证书签名的自签版本。安装与使用前提：

- 接受 UAC，并允许安装器将发布合约中固定的 CS Match HUD 证书添加到 `LocalMachine\TrustedPeople`
- Windows 11 的 Smart App Control 必须关闭，且使用期间保持关闭；程序只检测并打开设置页，不会自动关闭安全功能
- 企业 WDAC/代码完整性策略必须允许该发布者；安装器不会修改或绕过企业策略

安装完成且包、证书、loopback 与签名状态正常时，主程序会直接显示“已就绪”。用户按 `Win+G` 打开并固定 Widget 即可使用，无需返回主程序确认。

## 高级用户：手动安装

从 GitHub Release 或 CDN 下载 `CSMatchHudGameBarWidget-A.B.C.zip`，解压后以管理员身份运行 `install.ps1`。

`dist/` 内含：

- `CSMatchHudWidget.msix` — 预编译安装包
- `CSMatchHudWidget.cer` — 签名证书（安装时自动信任）
- `Dependencies/x64/*.appx` — 运行时依赖
- `install.ps1` — 一键安装（证书 + 卸载旧包 + 装包 + loopback 豁免）
- `release-contract.json` — 版本、Publisher、固定指纹和所有安装文件的 SHA-256 契约

发版产物仅为 **`CSMatchHudGameBarWidget-A.B.C.zip`**（zip 内包含上述安装文件）。

新包安装、签名验证和本地连接配置全部成功后，安装脚本会清理旧包名 `CSMatchHelper.GameBarWidget` 与 `CSMatchHelper.CounterStrafingHudWidget`。安装失败时不会删除旧包。

## 版本管理

Widget 使用独立版本，真源为 `gamebar-widget/widget-version.json`：

```bash
npm run widget:version:get
npm run widget:version:set 1.0.2
npm run widget:version:verify
```

构建前会自动同步到 `Package.appxmanifest` 的 `Identity Version`（四段版本，如 `1.0.2.0`）。

Widget 版本**不必与主程序 exe 版本相同**。每次主程序 GitHub Release `vX.Y.Z` 都会附带当前 Widget zip；若 Widget 未变更，发版时可复用已有 zip：

```bash
npm run widget:ensure-zip
```

## 开发者：构建发版包

前置：安装 Visual Studio **「通用 Windows 平台开发」** 工作负载。

首次构建前运行 `generate-signing-certificate.ps1`。脚本默认使用项目密码 `csmatchhud`，也可通过 `WIDGET_SIGNING_CERT_PASSWORD` 覆盖。生成后应在仓库外备份 `gamebar-widget/certs/CSMatchHudWidget.pfx` 与对应 CER；构建不会自动生成替代证书，指纹变化会直接失败。

运行：

```powershell
cd gamebar-widget
.\build-release.ps1
```

或从仓库根目录：

```bash
npm run build:widget
```

输出：

- `gamebar-widget/dist/` — 本地分发目录
- `release/gamebar-widget/CSMatchHudGameBarWidget-A.B.C.zip` — 发版 zip（由 `package-release.ps1` 生成）

单独打包 zip（需先构建 dist）：

```powershell
.\package-release.ps1
```

发版时 Widget 上传到 Lunaris project `cs-match-hud-widget`；GitHub Release 与主程序 exe 共用同一 tag `vX.Y.Z`，但 zip 文件名中的版本为 Widget 独立版本。

## 开发者：本地调试安装

不打包 msix，直接从源码 loose-file 注册（需开发者模式）：

```powershell
cd gamebar-widget
.\install.ps1
```

## 使用

1. 启动 CS 对局 HUD，从 HUD 工作台进入「急停 HUD」并开始记录
2. 进入 CS2（默认 DX11 全屏即可）
3. 按 `Win+G` 打开 Xbox Game Bar
4. 在小组件库中找到「**CS 对局 HUD**」，点击固定（Pin）

Widget 使用固定 **360×236 逻辑画布**。用户可以调整 Game Bar 窗口大小；整块设计画布按 `Uniform` 等比缩放并居中留边。分辨率、DPI 或窗口尺寸只改变整体缩放，不会改写模块布局。主程序「HUD 布局」页使用同一坐标与同一变换；Widget 上报的运行时尺寸只用于外框预览，不会写回布局。

在主程序「HUD 布局」中可在该窗口内自由移动和缩放三个顶层模块（急停 HUD、压枪轨迹、空中加速同步率）。「标准堆叠」只是模板。要贴游戏屏幕四角请用桌面悬浮 HUD。空白区域不拦截点击。

## 卸载

```powershell
cd gamebar-widget
.\uninstall.ps1
```

或在主程序侧调用 `uninstall_gamebar_widget`（后续可在设置页暴露）。

卸载会先删除包和 loopback，再只删除上述固定指纹在 `LocalMachine\TrustedPeople` 中的证书以及运行诊断标记；包卸载失败时不会删除证书。

## 能力边界

- **支持**: CS2 默认 DX11 全屏（flip-model / FSO）
- **不支持**: Vulkan 全屏（`-vulkan`）、极少数真 legacy 独占全屏

## 与主程序的耦合

- HTTP：`GET /snapshot` JSON 契约（camelCase）；默认 `127.0.0.1:39291`，端口冲突时主程序自动选用 `39291-39300` 并写入 `%LOCALAPPDATA%\CSMatchHud\gamebar-widget\ipc-port.json`，Widget 自动发现
- 布局：固定 360×236 逻辑画布；IPC 同时下发顶层 `frames`（绝对矩形，新 Widget）与旧 4 模块 `modules`（兼容旧 Widget）。`POST /widget-runtime` 回报布局 revision、实际窗口尺寸、DPI、固定状态、点击穿透与平台限制，运行时尺寸只读，不参与持久化。`POST /widget-layout` 仅保留给旧 Widget 兼容
- 安装/更新：由主程序 Tauri commands 代管（`get_gamebar_widget_status`、`check_gamebar_widget_update`、`install_or_update_gamebar_widget`）
- 更新发现：读取 GitHub latest release 中的 Widget zip 附件名；下载优先 Lunaris `cs-match-hud-widget`，失败回退 GitHub Release 附件

<div align="center">

<img src="https://github.com/user-attachments/assets/10ae99ab-5738-4780-a9c4-87ea0cdca1ba" width="128" height="128" alt="CS 对局 HUD" />

# CS 对局 HUD

[English](README.md)

面向 CS2 的 HUD 工作台。当前内置急停 HUD，后续 HUD 可作为独立模块继续扩展并并行运行。

[**软件下载**](https://cdn.lunaris.win/qianjiachun/cs-match-hud/cs-match-hud.exe?download) · [**GitHub Release**](https://github.com/qianjiachun/cs-match-hud/releases/latest)

</div>

## 当前功能

- **HUD 工作台**：集中展示 HUD 模块、运行状态、显示模式和快捷操作。
- **急停评估**：记录同轴方向切换时机，区分完美、优秀、偏早和偏晚。
- **开枪稳定**：记录开火瞬间的移动误差，展示近期分布与稳定占比。
- **两种显示方式**：无边框/窗口模式使用悬浮 HUD，独占全屏使用 Xbox Game Bar 小组件。
- **模块内配置**：急停 HUD 自主管理键位、判定、外观、GSI 和 Game Bar 设置。
- **全局设置**：仅保留语言、更新日志和关于。

![急停 HUD 实机效果](html/assets/screenshots/counter-strafing.png)

## 快速开始

1. 下载并运行 `cs-match-hud.exe`。
2. 在 HUD 工作台打开“急停 HUD”。
3. 首次选择“全屏模式”或“无边框/窗口模式”；选择会被记住。
4. 开始记录。若启用了 CS2 数据联动，软件会在此时按需配置专属 GSI 文件。
5. 在游戏内查看急停评估和开枪稳定反馈，在详情页查看统计与模块设置。

CS 对局 HUD 使用独立的产品身份保存设置和显示方式，不会读取或修改 CS 匹配助手的数据。

## HUD 模块

当前的“急停 HUD”是一个完整模块，包含：

- 急停评估悬浮 HUD
- 开枪稳定悬浮 HUD
- Xbox Game Bar 小组件
- 输入采集、统计和回放数据
- 键位、判定、外观、GSI 与小组件配置

后续 HUD 将通过仓库内置模块注册到工作台，每个模块拥有独立状态、生命周期和配置边界，可与其他 HUD 同时运行。

## CS2 数据联动

可选的数据增强使用 CS2 官方 GSI 接口确认武器、玩家与回合上下文，用于过滤持刀、投掷物、死亡、观战、冻结期、切出游戏和空仓点击等无效样本。GSI 不参与移速计算；断连或数据过期时会自动回退到基础模式。

软件不会在启动时静默安装 GSI。首次开始记录且数据联动已开启时，才会尝试创建并管理自己的 `gamestate_integration_cs_match_hud.cfg`；自动发现失败后可在模块设置中手动选择 CS2 目录。

## 系统要求

- Windows 10 或更高版本
- Microsoft Edge WebView2 Runtime
- 独占全屏模式需要 Xbox Game Bar
- 全局输入监听在部分环境中需要管理员权限

## 安全声明

- 不读取游戏内存，不注入游戏进程。
- 只监听用户配置的本机输入，并使用本地模型计算急停与开枪稳定指标。
- 可选 GSI 只创建和管理本软件专属配置，不修改其他 GSI 配置。
- 主程序、Widget、更新、本地存储和 GSI 均与 CS 匹配助手使用不同身份。

## 开发

```powershell
npm install
npm run dev
```

常用校验：

```powershell
npm test
npm run build:frontend
npm run version:verify
npm run widget:version:verify
npm run audit:boundaries
cargo check --manifest-path src-tauri/Cargo.toml
```

## 作者

小淳 · [GitHub](https://github.com/qianjiachun/) · [Bilibili](https://space.bilibili.com/193482)

MIT License

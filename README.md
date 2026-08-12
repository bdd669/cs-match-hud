<div align="center">

<img src="https://github.com/user-attachments/assets/10ae99ab-5738-4780-a9c4-87ea0cdca1ba" width="128" height="128" alt="CS Match HUD" />

# CS Match HUD

[简体中文](README.zh-CN.md)

A HUD workspace for CS2. The built-in counter-strafing HUD is the first module, with more independently managed HUD modules planned.

[**Download**](https://cdn.lunaris.win/qianjiachun/cs-match-hud/cs-match-hud.exe?download) · [**GitHub Releases**](https://github.com/qianjiachun/cs-match-hud/releases/latest)

</div>

## Current Features

- **HUD workspace:** See installed HUD modules, runtime status, display mode, and quick actions in one place.
- **Counter-strafing assessment:** Measure opposite-direction key transitions and classify timing as perfect, good, early, or late.
- **Shooting stability:** Measure movement error at fire time and review recent distribution and stability rate.
- **Two display modes:** Use transparent HUD windows in borderless/windowed CS2, or the Xbox Game Bar widget in exclusive fullscreen.
- **Module-owned settings:** The counter-strafing HUD owns its key bindings, thresholds, appearance, GSI, and Game Bar settings.
- **Focused global settings:** Language, changelog, and about information only.

![Counter-strafing HUD in CS2](html/assets/screenshots/counter-strafing.png)

## Quick Start

1. Download and run `cs-match-hud.exe`.
2. Open Counter-strafing HUD from the HUD workspace.
3. Choose Fullscreen or Borderless/Windowed on first use. The choice is remembered.
4. Start recording. If CS2 data integration is enabled, the app configures its dedicated GSI file on demand at this point.
5. Read live counter-strafing and shooting feedback in game, then review statistics and settings in the module view.

CS Match HUD stores its settings and display-mode choice under its own product identity. It does not import or alter CS Match Helper data.

## HUD Module Boundary

The current Counter-strafing HUD module includes:

- Counter-strafing assessment overlay
- Shooting stability overlay
- Xbox Game Bar widget
- Input capture, statistics, and local records
- Key binding, threshold, appearance, GSI, and widget configuration

Future built-in HUDs register with the workspace through the same module contract. Each module owns its lifecycle, status, and configuration, and can run alongside other HUDs.

## CS2 Data Integration

Optional enhanced context uses CS2's official GSI interface to identify weapon, player, and round state. It filters invalid samples such as knife or grenade clicks, death and spectating, freeze time, an unfocused game, and empty-magazine clicks. GSI does not calculate movement speed; stale or disconnected data falls back to the basic model.

The app no longer installs GSI silently at startup. When recording starts for the first time with integration enabled, it attempts to create and manage only `gamestate_integration_cs_match_hud.cfg`. If discovery fails, select the CS2 directory manually from module settings.

## Requirements

- Windows 10 or later
- Microsoft Edge WebView2 Runtime
- Xbox Game Bar for exclusive fullscreen
- Administrator access may be required for global input capture

## Safety

- Does not read game memory or inject code into the game process.
- Observes only configured local input and computes HUD metrics locally.
- Optional GSI owns only this app's dedicated configuration file.
- Executable, package, update, storage, GSI, and Widget identities are isolated from CS Match Helper.

## Development

```powershell
npm install
npm run dev
```

Validation commands:

```powershell
npm test
npm run build:frontend
npm run version:verify
npm run widget:version:verify
npm run audit:boundaries
cargo check --manifest-path src-tauri/Cargo.toml
```

## Author

Xiaochun · [GitHub](https://github.com/qianjiachun/) · [Bilibili](https://space.bilibili.com/193482)

MIT License

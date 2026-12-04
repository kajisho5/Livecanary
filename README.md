<p align="center"><img src="assets/logo/logo-on-dark.png" alt="Livecanary" height="80"></p>

# Livecanary

**A read-only canary for your streaming PC.** It sits in the tray, looks at OBS Studio and the
PC it runs on, and tells you about the things that tend to go wrong *before* they do.

When nothing is found the window stays white on dark, with no colour. Amber marks something to check. Red marks something that has gone wrong right now.

![Three states of the Livecanary window](docs/screens/overview.png)

> Livecanary is a third-party tool. It is not made by, endorsed by or affiliated with the OBS
> Project. "OBS" and "OBS Studio" are names of their software.

[日本語の説明はこちら](docs/ja/README.md)

## What it does

Livecanary starts by **probing**: it collects facts about OBS and the PC, and marks each one as
*confirmed* (with how it was checked) or *unknown*. Nothing is guessed. Everything else is built
on those facts.

| | What it looks at | In this version |
|---|---|---|
| 01 Devices and drivers | Known problems for your OBS version and devices | The row exists, but there are no compatibility rules yet, so it always says **No data**. It never says "clear" without a rule. |
| 02 Settings | PC and OBS settings that are risky for a live show | USB power saving (Windows, also when Power Options hides the setting), audio enhancements on a playback device OBS uses (Windows), plain-MP4 recording, OBS not running as administrator |
| 03 Early signs | Things slowly getting worse | Audio falling behind, read from the OBS log. Nothing else yet. |
| 04 Incidents | A device dropping out, OBS stopping while live | Yes, with a clue about which side went first |
| 05 Changes | What differs from a baseline you saved (last night's rehearsal) | OBS version, plugins, settings, devices, drivers, OS, audio enhancements per device (Windows) |

While a stream is live, nothing appears on screen: only the tray icon changes. You can choose to
see alerts in Settings.

## What it never does

- It never changes a setting in OBS or on the PC. It shows you the steps and can open the right
  settings screen; you make the change.
- It never sends anything about your PC anywhere. This version makes no network connections.
- It never reads your stream key. The file that holds it is never opened.
- It never opens your capture devices or audio devices, so it cannot fight OBS for them.
  For audio devices it reads the name and the stored settings only; no stream is opened.

## Status: 0.1, an early build

Read this before relying on it.

- **Tested by automated checks only.** The parsers, rules, change detection and incident logic
  have tests, and the real probe runs on GitHub's Windows and macOS machines on every change.
  It has **not yet been tried on a real streaming PC with OBS and capture hardware.**
- **The apps are not signed.** Windows shows a SmartScreen warning. The macOS build is ad-hoc
  signed only and is not notarized, so macOS will refuse to open it without extra steps.
- **How much load it adds has not been measured.** Device listing uses PowerShell on Windows and
  `system_profiler` on macOS: every 15 seconds normally, every 30 seconds while live.
- "Clear so far" means no sign of trouble was found. It is not a guarantee.

Not in this version yet: connecting to OBS over WebSocket (needed for dropped-frame and network
signs), silent-stream detection, downloading new rules, per-device power settings, automatic
baselines.

## Install

Download the installer for your system from [Releases](https://github.com/kajisho5/livecanary/releases).

## The probe, on its own

The same read-only probe is available as a command. It prints what Livecanary can see as JSON,
which is also handy when asking someone (or an AI agent) for help:

```
cargo run -p livecanary-core --bin livecanary-probe -- --pretty
```

## The status file

Livecanary writes its current result (`clear`, `look`, `alert` or `unknown`, and the rules that
found something) into `status.json` in its own data folder, so that another program on the same
PC, such as Livecarrier, can read it. It holds rule results only. Nothing is sent anywhere. See
[`docs/status-file.md`](docs/status-file.md).

## Rules

Rules live in [`rules/`](rules) as plain JSON. A rule is data only and cannot run anything. Every
rule must name its sources and the date they were last checked; a rule without a source is
rejected by the tests. A rule that nobody has re-checked for a year is marked as stale and is
never shown louder than a caution. See [`rules/README.md`](rules/README.md).

## Build it yourself

You need Rust, Node.js 22 and the [Tauri prerequisites](https://tauri.app/start/prerequisites/).

```
npm ci
cargo test -p livecanary-core
npx tauri build
```

`npm run dev` opens the window in a browser with made-up preview data, for working on the design.

## License

MIT. Livecanary was written with the help of an AI coding assistant.

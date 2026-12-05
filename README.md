<p align="center"><img src="assets/logo/app-icon-256.png" width="128" alt="Livecanary app icon"></p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo/logo-on-dark.svg">
    <img src="assets/logo/logo-on-light.svg" height="48" alt="Livecanary">
  </picture>
</p>

<p align="center"><b>A read-only canary for your streaming PC.</b><br>
It sits in the tray, reads OBS Studio and the PC it runs on, and points at the things that tend to go wrong before the show.<br>
It never changes a setting, never sends anything about your PC, and never reads your stream key.</p>

<p align="center">
  <a href="https://github.com/kajisho5/Livecanary/releases"><b>Download</b></a> ·
  <a href="https://kajisho5.github.io/Livecanary/">Website</a> ·
  <a href="#what-it-looks-at">What it looks at</a> ·
  <a href="#what-it-never-does">What it never does</a> ·
  <a href="docs/ja/README.md">日本語</a>
</p>

<p align="center">
  <a href="https://github.com/kajisho5/Livecanary/releases"><img alt="Latest release" src="https://img.shields.io/github/v/release/kajisho5/Livecanary?include_prereleases&label=release"></a>
  <a href="https://github.com/kajisho5/Livecanary/actions/workflows/build.yml"><img alt="Build" src="https://github.com/kajisho5/Livecanary/actions/workflows/build.yml/badge.svg"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/github/license/kajisho5/Livecanary"></a>
</p>

![The Livecanary window in three states: two things to look at, nothing to look at, and a problem right now](docs/screens/overview.png)

When nothing is found, the window has no colour. Amber marks something to check before going
live. Red marks a problem right now. The device names in the pictures are made up.

> Livecanary is a third-party tool. It is not made by, endorsed by or affiliated with the OBS
> Project. "OBS" and "OBS Studio" are names of their software.

## What it does

Livecanary starts with a **probe**: it collects facts about OBS and the PC, and marks each one
as *confirmed* (with how it was checked) or *unknown*. Nothing is guessed. A rule that needs a
fact that could not be read does not fire, and the window says "could not read", never "clear".

The window is one checklist with five rows, read from top to bottom:

1. **Devices and drivers.** Known problems with this OBS version and these devices. Nothing yet: there are no compatibility rules, so this row always says there is no rule for your devices. It never says "clear" without a rule.
2. **Settings.** PC and OBS settings that are risky for a live show. The checks are listed below.
3. **Early signs.** Things slowly getting worse. Today that is audio falling behind, read from the OBS log, and nothing else.
4. **Incidents.** A device disappearing, or OBS stopping while live, with a clue about which side went first.
5. **Changes.** What differs from the baseline you saved (for example, last night's rehearsal): OBS version, plugins, recording format, output mode and reconnect setting; devices and drivers; OS version; USB power saving; sleep timers; audio enhancements and exclusive mode per device, and the Communications setting (Windows).

While a stream is live, nothing appears on screen: only the tray icon changes. You can choose to
see alerts while live in Settings. A stream from a plugin is not in OBS's log, so by default the
window also stays down, and no new version is looked for, for as long as OBS is open (you can turn
this off in Settings). If something got worse meanwhile, the window comes up once when OBS is
closed. Events are kept in a timeline on the PC for 30 days. The
window is in English and Japanese.

## What it looks at

Every rule is a JSON file in [`rules/`](rules) that names its sources and the date they were
last read. These are all the rules in version 1.2.0 (13 files; three of them make up the USB check):

- **USB power saving (USB selective suspend) is on.** Windows. Windows can pause an idle USB
  device. For capture devices, cameras and audio interfaces this can cause a disconnect.
  Livecanary shows the steps to turn it off.
  Source: [Microsoft](https://learn.microsoft.com/windows-hardware/drivers/usbcon/usb-selective-suspend)
- **The same, on a PC where Power Options hides the setting.** Windows. The setting is read
  through the Windows power API, so it is read even when hidden. The steps use the `powercfg`
  command Microsoft gives. On a PC that has no such setting, Livecanary says the check does not
  apply.
  Source: [Microsoft](https://learn.microsoft.com/troubleshoot/microsoftteams/teams-rooms-and-devices/usb-selective-suspend-status-unhealthy)
- **Audio enhancements are on for a playback device that OBS uses.** Windows. Enhancements can
  cause distortion or crackling on some devices. Livecanary names the devices and shows
  Microsoft's steps. Turning them off does not always fix a sound problem.
  Source: [Microsoft](https://support.microsoft.com/windows/fix-distorted-or-crackling-audio-in-windows-5304e452-38a6-4f3b-83cd-664beb3e68aa)
- **Another app can take a device OBS uses, even while OBS uses it.** Windows. The device allows
  exclusive mode and gives it priority. Microsoft says that while an app has exclusive control,
  audio from other apps on that device is silenced. Livecanary names the devices OBS uses, both
  playback and recording, and shows the steps.
  Source: [Microsoft](https://learn.microsoft.com/windows/win32/coreaudio/exclusive-mode-streams)
- **Another app can take a device OBS uses while it is not in use.** Windows. The device allows
  exclusive mode without priority. If another app takes it first, OBS can fail to use it.
  Sources: [Microsoft](https://learn.microsoft.com/windows/win32/coreaudio/exclusive-mode-streams),
  [Microsoft](https://learn.microsoft.com/windows/win32/api/audioclient/nf-audioclient-iaudioclient-initialize)
- **Windows lowers other sounds while a call is going on.** Windows. The Communications setting
  of the Sound control panel lowers or mutes other sounds when Windows detects communications
  activity (by 80% by default). The PC sound OBS captures can become quieter or silent.
  Source: [Microsoft](https://learn.microsoft.com/windows/win32/coreaudio/stream-attenuation)
- **Recordings are saved as plain MP4.** Windows and macOS. If OBS or the PC stops in the middle
  of a recording, a plain MP4 file can become unreadable.
  Source: [OBS log analyzer](https://obsproject.com/analyzer)
- **OBS is not running as administrator.** Windows. Shown as information only. Nothing is wrong
  by itself.
  Source: [OBS log analyzer](https://obsproject.com/analyzer)
- **This PC reaches the internet over Wi-Fi.** Windows. OBS's help says Wi-Fi may be unstable
  for streaming and recommends a wired connection. Livecanary looks at the default route Windows
  prefers and the kind of adapter it goes through.
  Sources: [OBS help](https://obsproject.com/kb/stream-connection-troubleshooting),
  [Microsoft](https://learn.microsoft.com/windows-server/networking/technologies/network-subsystem/net-sub-interface-metric)
- **Windows is waiting for a restart to finish updates.** Windows. Microsoft says that after
  Windows installs an update, it attempts to restart automatically outside of active hours.
  Sources: [Microsoft](https://learn.microsoft.com/windows/win32/api/wuapi/nf-wuapi-isysteminformation-get_rebootrequired),
  [Microsoft](https://learn.microsoft.com/windows/deployment/update/waas-restart)
- **OBS dropped frames in the last stream** (shown under early signs). Windows and macOS. Read
  from the line OBS writes in its log when a stream ends. OBS's help says dropped frames mean the
  connection to the server is not stable or cannot keep up with the bitrate.
  Source: [OBS help](https://obsproject.com/kb/stream-connection-troubleshooting)
- **This PC restarted without shutting down cleanly in the last 7 days** (shown under early
  signs). Windows. Read from event 41 (Kernel-Power) in the System log. Microsoft says this can
  happen if the system stopped responding, crashed, or lost power unexpectedly.
  Source: [Microsoft](https://learn.microsoft.com/troubleshoot/windows-client/performance/event-id-41-restart)

OBS's help pages say that they are still a work in progress.

<p align="center"><img src="docs/screens/audio.png" width="360" alt="The Livecanary window showing that audio enhancements are on for two devices OBS uses, and that USB power saving is on"></p>

On macOS, the only settings rule that applies today is the MP4 one. Incidents, changes, and the
audio-lag and dropped-frames signs work on both systems.

**Devices and drivers.** No rule covers a device yet. The row lists the devices named in the OBS
log, with their driver versions when Windows gives one.

**Exclusive mode and the Communications setting are read by an undocumented method.** Microsoft
documents what these settings do, but not where Windows stores them. Livecanary reads the place
where Windows stored each setting when it was changed in the Sound control panel on GitHub's
Windows machines (Windows Server 2022 and 2025, with a virtual sound device). A device or user
whose setting was never changed has no stored value; Livecanary then takes it to have the Windows
default that Microsoft documents (exclusive mode allowed with priority; other sounds reduced by
80%), and the finding says so. A stored value other than the ones seen is "could not read".
A Windows update could move these settings; this has not been seen.

**Graphs of this PC.** Under Early signs, Livecanary draws small lines for the last 10 minutes:
what the whole PC sends and receives, and how much of the CPU, the GPU and the memory is in use.
"See 30 minutes" shows one graph for each. Every 5 seconds it reads the operating system's own
counts. Nothing is sent to measure the line, and the numbers are kept in memory for 30 minutes
only; they are not written to a file. Sending and receiving are what the whole PC moves, not what
your line can carry. Livecanary does not judge these numbers as high or low.

- Windows: `GetIfTable2` (hardware network interfaces that have IP bound), `GetSystemTimes`, `GlobalMemoryStatusEx`,
  and the "GPU Engine" performance counters, taking the busiest engine as Task Manager does
  ([Microsoft's DirectX blog](https://devblogs.microsoft.com/directx/gpus-in-the-task-manager/);
  no reference page for the counter itself was found). On a PC with more than 64 processors the
  CPU is "Unknown", because Windows then gives the time of one processor group only.
- macOS: `sysctl` with `NET_RT_IFLIST2` (64-bit totals of Ethernet and Wi-Fi), `host_statistics`
  and `host_statistics64`. Apple documents these only in its headers and kernel sources. Memory is
  worked out by Livecanary from those counts and shown as approximate. The GPU is always
  "Unknown": no documented way to read it was found.
- A number that could not be read is a dotted line and "Unknown", never zero.
- On GitHub's Windows machines (virtual machines), two network adapters counted the same
  download in full: the virtual-machine adapter and the SR-IOV adapter under it. Only the one
  with IP bound is counted, as Microsoft says nothing else can bind to the SR-IOV adapter. A
  Windows PC whose network hardware is given to a Hyper-V virtual switch has no hardware adapter
  with IP bound, so sending and receiving are "Unknown" there (not tried).

## What it never does

- **It never changes a setting** in OBS or on the PC. It shows the steps and can open the right
  settings screen; you make the change. The only things it writes are its own files in its own
  data folder (settings, baseline, timeline, the answer of the last update check, `status.json`, a
  copy of each of the first four, and its crash records) and its own start-with-the-PC entry, which you can turn off in Settings.
- **It sends nothing about your PC.** Its only connection, once you allow it, is to ask GitHub
  once a day whether there is a newer version, never while you are live or recording. GitHub sees
  your IP address, as it does for any web page. It downloads no update: you install a new version
  yourself from the release page. Fonts are inside the app. There is no usage reporting. You can
  turn the check off in Settings.
- **It never reads your stream key.** The OBS file that holds it (`service.json`) is never opened.
- **It never opens your devices.** For capture and audio devices it reads names, driver
  information and stored settings only. No video or audio stream is opened, so it cannot fight
  OBS for a device.
- **It shows nothing on screen while you are live**, unless you ask for alerts in Settings.

## Install

Get the installer from the [Releases page](https://github.com/kajisho5/Livecanary/releases).
The newest version is at the top. A new version is first published as a pre-release and becomes
the latest release 3 days later. Livecanary tells you only about the latest release. Installing a
new version over the old one leaves Livecanary's own folder as it is, with your settings, baseline
and timeline (checked with the real installers on GitHub's Windows and macOS machines).

- Windows (64-bit): `Livecanary_<version>_x64-setup.exe`
- macOS (Apple silicon and Intel): `Livecanary_<version>_universal.dmg`. Up to version 0.8.1
  the Mac app was for Apple silicon only, named `Livecanary_<version>_aarch64.dmg`

**Signing**

- Windows: the installer has no code signature, so Windows shows a SmartScreen warning.
- macOS: from version 0.8.1, the app is signed with a Developer ID and notarized by Apple. On
  GitHub's macOS machine, the .dmg was marked as downloaded by a browser, and macOS's own check
  (`spctl`) accepted the app as "Notarized Developer ID"; the app then started. This has not been
  tried on a real Mac. Version 0.8.0 and earlier are not notarized: Apple describes how to
  [open an app from an unknown developer](https://support.apple.com/guide/mac-help/mh40616/mac).

From version 0.9.0 the Mac app is one app for both Apple silicon and Intel Macs (a universal
binary). It was started on GitHub's Apple silicon and Intel macOS machines, not on a real Mac.

There is no Linux build.

## Status

**Version 1.2.0. Not yet tried on a real streaming PC.** Read this before relying on it.

Checked:

- The core (parsers, rules, change detection, incident logic, status file) has automated tests.
- On every change, the real probe runs on GitHub's Windows and macOS machines, and the built
  app is started there to check that it runs and writes its files.
- On GitHub's Windows machine, the USB setting was read through the real power API, and was
  still read after it was hidden with `powercfg`.
- On GitHub's Windows machines (Windows Server 2022 and 2025), with a virtual sound device
  (VB-CABLE), each exclusive mode check box and each Communications choice was changed in the
  Sound control panel. The value Windows stored changed each time, and Livecanary's own probe
  read the state that was left.
- Every screen was opened in a browser at the window's size, in English and Japanese, with
  sample data.
- On GitHub's Windows and macOS machines, the built app's settings file was damaged on purpose
  and the app was started again: it kept running, kept the damaged file and wrote its result.
- The graphs' numbers on GitHub's Windows (Server 2025) and macOS machines: sending, receiving,
  CPU and memory were read; the GPU was read on Windows. During a 50 MB download, the bytes
  received grew by 1.01 times the file on Windows and 1.05 times on macOS. One reading took
  about 1 ms on Windows and 0.1 ms on macOS.

Not checked:

- **A real streaming PC with OBS, capture hardware and audio hardware.** Livecanary has not been
  tried on one yet.
- **Reading audio settings from real sound hardware.** On GitHub's Windows machines only a
  virtual sound device was used. Audio enhancements have not been seen read from any device.
- Exclusive mode and the Communications setting on Windows 10 or 11 desktop editions, or with
  Windows shown in a language other than English.
- A PC whose power plan really lacks the USB setting (only a made-up setting was tried).
- The window and tray icons on a real Windows or Mac desktop.
- **A real crash of the built app.** Writing a crash record is tested in the core's tests on
  Windows, macOS and Linux, not by crashing the app itself. A stop that leaves no chance to
  write (the process is killed, the PC loses power) leaves no record.
- Whether the built app's window reports its fonts correctly (seen only in a browser).
- How much load it adds. Livecanary looks every 5 seconds, lists devices every 15 seconds
  (every 30 seconds while live) using PowerShell on Windows and `system_profiler` on macOS.

Not in this version: compatibility rules for devices and drivers, connecting to OBS over
WebSocket (needed for dropped-frame and network signs), silent-stream detection, getting new
rules without a new version, per-device power settings, automatic baselines.

**Clear is not a guarantee.** "Nothing to look at" means the rules Livecanary has found no sign
of trouble on this PC. It does not mean the show is safe. Each version's details are in
[`docs/release-notes/`](docs/release-notes).

## When Livecanary itself has a problem

Livecanary is meant to keep looking even when a part of it fails.

- **Its own files.** Settings, the baseline and the timeline are written under another name and
  then moved into place, so a file is never half-written. The content being replaced is kept as
  a copy (`settings.json.good`). If a file cannot be read, the copy is used, the unreadable file
  is kept (`settings.json.damaged`), and the window says so. Nothing is silently reset.
- **Self-check.** When it starts, Livecanary checks that its built-in fonts and rules loaded,
  that its files could be read and that its data folder can be written. A part that failed is
  shown first on the checklist; the other checks carry on. See Settings, then Self-check.
- **Crash records.** If a part of Livecanary stops unexpectedly, it writes a record into its
  data folder (`crashes/`), kept for 30 days. Nothing is sent. Settings, then Crash records,
  can put the records into one text file in the `exports` folder for you to read and, if you
  choose, to hand to someone. The error text can hold folder names and device names.
- While you are live or recording, none of this appears on screen.

## The status file

Livecanary writes its current result into `status.json` in its own data folder, so that another
program on the same PC can read it. It holds the result as a whole (`clear`, `look`, `alert` or
`unknown`) and the rules that found something. `unknown` means a rule could not be judged; it is
never written as `clear`. The file holds no device details, no PC name and no user name, and it
is not sent anywhere. See [`docs/status-file.md`](docs/status-file.md).

## Adding a rule

A rule is one JSON file in [`rules/`](rules). It is data only and cannot run anything.

- It must name at least one source (`https://` address) and the date the source was last read.
  The tests reject a rule without them.
- Its wording goes only as far as the source does: "can cause", not "will cause".
- A rule nobody has re-read for a year is marked as stale.

The format is in [`rules/README.md`](rules/README.md).

## Build it yourself

You need Rust and Node.js 22. For the app itself you also need the
[Tauri prerequisites](https://tauri.app/start/prerequisites/).

```
cargo test -p livecanary-core
cargo clippy -p livecanary-core --all-targets -- -D warnings
npm ci
npm run build
```

These four work on Linux, macOS and Windows. The app is built on Windows or macOS:

```
npx tauri build
```

The read-only probe is also a command. It prints what Livecanary can see as JSON:

```
cargo run -p livecanary-core --bin livecanary-probe -- --pretty
```

`npm run dev` opens the window in a browser with made-up sample data, for working on the design
(`?scene=check`, `clear`, `alert`, `waiting` or `audio`; add `&lang=ja` for Japanese).

The design is written down in [`docs/design.ja.md`](docs/design.ja.md) (Japanese) and
[`DESIGN.md`](DESIGN.md) (Japanese).

## The family

Livecanary is one of three tools for the streaming PC. They share one look.

| Tool | What it is for | State |
|---|---|---|
| **Livecanary** | Reads the PC and OBS, and warns | Version 1.2.0 |
| [Livecarrier](https://github.com/kajisho5/Livecarrier) | Sends a stream out, and nothing else | Design stage. Nothing to download yet |
| [Livenest](https://github.com/kajisho5/Livenest) | Checks and sets up a PC for streaming, item by item | Design stage. Nothing to download yet |

## License

[MIT](LICENSE). Livecanary was written with the help of an AI coding assistant.

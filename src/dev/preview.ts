// Design preview data, used only when the window is opened in a plain browser during
// development (`npm run dev`). It is not included in the app. Every device name is made up.
// Choose a scene with ?scene=check|clear|alert|waiting|audio|crashed|damaged and a language
// with ?lang=ja. The graphs of the PC take ?load=mac (no GPU, memory worked out) or
// ?load=starting (nothing read yet). New versions take ?update=first|newer|major|none|failed|off
// (the default is "up to date").

import type { CrashList, Finding, LoadPoint, LoadView, Outcome, Part, Report, Row, SelfReport, Settings, TimelineEvent, UpdateView } from "../types";

// The landing page draws these scenes while it is built, where there is no window.
const params = new URLSearchParams(typeof window === "undefined" ? "" : window.location.search);
const scene = params.get("scene") ?? "check";

const usb: Finding = {
  rule_id: "win-usb-selective-suspend",
  pillar: "settings",
  level: "warn",
  title: { en: "USB power saving is on", ja: "USBの省電力が有効です" },
  message: {
    en: "Windows can pause a USB device while it is idle. For capture devices, cameras and audio interfaces this can cause a disconnect.",
    ja: "使っていない間にWindowsがUSB機器を止めることがあります。キャプチャー機器・カメラ・オーディオ機器では、接続が切れる原因になることがあります。",
  },
  fix: [
    { en: "Open Power Options in Control Panel.", ja: "コントロールパネルの「電源オプション」を開きます。" },
    { en: "Next to your current plan, choose Change plan settings, then Change advanced power settings.", ja: "今のプランの横にある「プラン設定の変更」→「詳細な電源設定の変更」を選びます。" },
    { en: "Expand USB settings, then USB selective suspend setting.", ja: "「USB設定」→「USBのセレクティブ サスペンドの設定」を開きます。" },
    { en: "Set it to Disabled and choose Apply.", ja: "「無効」にして「適用」を押します。" },
  ],
  open: "windows-power-options",
  names: [],
  sources: ["https://learn.microsoft.com/windows-hardware/drivers/usbcon/usb-selective-suspend"],
  checked: "2026-12-04",
  stale: false,
};

const notAdmin: Finding = {
  ...usb,
  rule_id: "obs-not-admin",
  level: "info",
  title: { en: "OBS is not running as administrator", ja: "OBSが管理者として動いていません" },
  message: { en: "OBS's own log analyzer lists this as information.", ja: "OBS公式のログ解析ツールが「情報」として挙げる項目です。" },
  fix: [],
  open: null,
  sources: ["https://github.com/obsproject/loganalyzer"],
};

const enhancements: Finding = {
  ...usb,
  rule_id: "win-audio-enhancements-on",
  title: { en: "Audio enhancements are on for a device OBS uses", ja: "OBSが使う機材で、オーディオ拡張機能が有効です" },
  message: {
    en: "Audio enhancements can cause distortion or crackling on some devices. Microsoft lists turning them off as a step for audio problems.",
    ja: "オーディオ拡張機能は、機材によっては音のひずみや雑音の原因になることがあります。Microsoftも、音の問題の対処として、オフにすることを案内しています。",
  },
  fix: [
    { en: "Open Start, then Settings, System, Sound.", ja: "「スタート」→「設定」→「システム」→「サウンド」を開きます。" },
    { en: "Under Output, select the device named here.", ja: "「出力」で、ここに出ている機材を選びます。" },
    { en: "Find Audio enhancements and set it to Off.", ja: "「オーディオ拡張機能」を「オフ」にします。" },
    { en: "Test the sound in OBS. Turning this off does not always fix a sound problem.", ja: "OBSで音を確かめます。オフにしても、音の問題が直るとは限りません。" },
    { en: "Restart Livecanary so that it reads the setting again.", ja: "Livecanaryを起動し直して、設定を読み直させます。" },
  ],
  open: "windows-sound-settings",
  names: ["Speakers (Nimbus Audio 8)", "Headphones (Delta Capture 4K Monitor Output Channel 3 and 4)"],
  sources: ["https://support.microsoft.com/windows/fix-distorted-or-crackling-audio-in-windows-5304e452-38a6-4f3b-83cd-664beb3e68aa"],
};

const usbHidden: Finding = {
  ...usb,
  rule_id: "win-usb-selective-suspend-hidden",
  message: {"en": "Windows can pause a USB device while it is idle. For capture devices, cameras and audio interfaces this can cause a disconnect. On this PC, Power Options does not show this setting, so it is changed with a command.", "ja": "使っていない間にWindowsがUSB機器を止めることがあります。キャプチャー機器・カメラ・オーディオ機器では、接続が切れる原因になることがあります。このPCでは、電源オプションにこの設定が表示されません。そのため、コマンドで変更します。"},
  fix: [{"en": "Open the Start menu, type cmd, and open Command Prompt.", "ja": "スタートメニューで「cmd」と入力し、「コマンド プロンプト」を開きます。"}, {"en": "Run this command: powercfg /SETACVALUEINDEX SCHEME_CURRENT 2a737441-1930-4402-8d77-b2bebba308a3 48e6b7a6-50f5-4782-a5d4-53bb8f07e226 0", "ja": "次のコマンドを実行します：powercfg /SETACVALUEINDEX SCHEME_CURRENT 2a737441-1930-4402-8d77-b2bebba308a3 48e6b7a6-50f5-4782-a5d4-53bb8f07e226 0"}, {"en": "The command turns the setting off for the current power plan while the PC is plugged in. It is Microsoft's own step for this setting.", "ja": "このコマンドは、今の電源プランの、電源につないでいるときの設定を無効にします。Microsoftがこの設定のために案内している手順です。"}, {"en": "Restart Livecanary so that it reads the setting again.", "ja": "Livecanaryを起動し直して、設定を読み直させます。"}, {"en": "This is saved per power plan. If the plan changes, check again.", "ja": "この設定は電源プランごとに保存されます。プランが変わったら、もう一度確認してください。"}],
  open: null,
};

const dropped: TimelineEvent = {
  at: "2026-12-04T14:32:10+09:00",
  kind: "device_removed",
  level: "critical",
  text: { en: "Nimbus Audio 8 dropped out", ja: "Nimbus Audio 8 が切れました" },
  device: "Nimbus Audio 8",
  clue: null,
};

const events: TimelineEvent[] = [
  { at: "2026-12-03T22:10:00+09:00", kind: "obs_stopped", level: "info", text: { en: "OBS closed", ja: "OBSが終了しました" } },
  { at: "2026-12-04T13:05:00+09:00", kind: "obs_started", level: "info", text: { en: "OBS started", ja: "OBSが起動しました" } },
  { at: "2026-12-04T13:20:00+09:00", kind: "stream_started", level: "info", text: { en: "Stream started", ja: "配信が始まりました" } },
  dropped,
  {
    at: "2026-12-04T14:32:40+09:00",
    kind: "obs_lost_device",
    level: "critical",
    text: { en: "OBS lost Nimbus Audio 8", ja: "OBSが Nimbus Audio 8 を見失いました" },
    device: "Nimbus Audio 8",
    clue: {
      en: "The operating system lost the device first, then OBS. The device, its cable or its port is the more likely side.",
      ja: "先にOSが機材を見失い、その後OBSも見失っています。機材・ケーブル・差し込み口の側の可能性が高いです。",
    },
  },
  { at: "2026-12-04T14:35:00+09:00", kind: "device_returned", level: "info", text: { en: "Nimbus Audio 8 connected", ja: "Nimbus Audio 8 がつながりました" }, device: "Nimbus Audio 8" },
];

const row = (id: Row["id"], status: Row["status"], en: string, ja: string, extra: Partial<Row> = {}): Row => ({
  id,
  status,
  summary: { en, ja },
  findings: [],
  changes: [],
  events: [],
  ...extra,
});

const devices = [
  { id: "USB\\A1", name: "Delta Capture 4K", class: "Camera", driver_version: "1.2.3.4", status: "OK", used_by_obs: true },
  { id: "SWD\\1", name: "Line (Nimbus Audio 8)", class: "AudioEndpoint", driver_version: null, status: "OK", used_by_obs: true },
  { id: "USB\\B2", name: "Orbit Cam S", class: "Camera", driver_version: "10.0.26100.1", status: "OK", used_by_obs: false },
];

const base: Report = {
  state: "clear",
  generated_at: "2026-12-04T12:00:00+09:00",
  os: "windows",
  obs_running: true,
  obs_running_known: true,
  obs_version: "33.0.1",
  live: false,
  live_known: true,
  recording: false,
  rows: [
    row("compat", "no_data", "No rule covers these devices yet", "この機材に当てはまるルールはまだありません"),
    row("settings", "clear", "Nothing found by the 3 rules that apply here", "このPCに当てはまるルール 3 件では、何も見つかりませんでした"),
    row("signs", "clear", "No audio lag in the OBS log. Other signs are not watched in this version.", "OBSのログに音声の遅れはありません。ほかの予兆はこのバージョンではまだ見ていません。"),
    row("incidents", "clear", "Nothing has dropped out", "切断や停止はありません"),
    row("changes", "clear", "Same as your saved baseline", "保存した基準から変わっていません"),
  ],
  devices,
  unknown: [{ key: "obs.reconnect", why: "not written in the current OBS profile" }],
  rules_date: "2026-12-04",
  baseline_at: "2026-12-03T21:40:00+09:00",
};

const withRow = (r: Report, next: Row): Report => ({ ...r, rows: r.rows.map((x) => (x.id === next.id ? next : x)) });

export const scenes: Record<string, Report> = {
  clear: base,
  check: {
    ...withRow(
      withRow(base, row("settings", "check", usb.title.en, usb.title.ja, { findings: [usb, notAdmin] })),
      row("changes", "check", "3 thing(s) differ from your baseline", "基準と違う点が 3 件あります", {
        changes: [
          { key: "device.removed:Line (Nimbus Audio 8)", level: "warn", title: { en: "Line (Nimbus Audio 8) is no longer connected", ja: "Line (Nimbus Audio 8) がつながっていません" }, was: "connected", now: "not found" },
          { key: "device.moved:Delta Capture 4K", level: "info", title: { en: "Delta Capture 4K is connected differently (another port or hub)", ja: "Delta Capture 4K のつなぎ方が変わりました（別の差し込み口やハブ）" }, was: "USB\\VID_0000&PID_0001\\A1", now: "USB\\VID_0000&PID_0001\\HUB3" },
          { key: "os.version", level: "info", title: { en: "The operating system was updated", ja: "OSが更新されました" }, was: "Windows 11 (26100)", now: "Windows 11 (26200)" },
        ],
      }),
    ),
    state: "check",
  },
  audio: {
    ...withRow(base, row("settings", "check", enhancements.title.en, enhancements.title.ja, { findings: [enhancements, usbHidden] })),
    state: "check",
  },
  alert: {
    ...withRow(base, row("incidents", "alert", dropped.text.en, dropped.text.ja, { events: [dropped, events[3]] })),
    state: "alert",
    live: true,
  },
  // Livecanary's own trouble, on an otherwise clear checklist.
  crashed: base,
  damaged: base,
  waiting: {
    ...withRow(base, row("changes", "no_data", "No baseline saved yet", "比べる基準がまだ保存されていません")),
    state: "waiting",
    obs_running: false,
    baseline_at: null,
  },
};

const updateScene = params.get("update");

let current: Settings = {
  language: params.get("lang") === "ja" ? "ja" : "en",
  language_chosen: true,
  show_alerts_while_live: false,
  quiet_while_obs_open: true,
  autostart: true,
  updates: updateScene === "first" ? "not_asked" : updateScene === "off" ? "off" : "allowed",
};

export const report = (): Report => scenes[scene] ?? scenes.check;
export const timeline = (): TimelineEvent[] => (scene === "waiting" ? [] : events);
export const saveBaseline = (): Report => report();
export const settings = (): Settings => current;
export const setSettings = (next: Settings): Settings => (current = next);

const clearPart = (id: Part["id"], en: string, ja: string): Part => ({ id, status: "clear", detail: { en, ja } });

const parts: Part[] = [
  clearPart("fonts", "All 6 loaded", "6つすべて読み込めました"),
  clearPart("rules", "6 loaded", "6件を読み込めました"),
  scene === "damaged"
    ? {
        id: "settings",
        status: "check",
        detail: {
          en: "Damaged. Livecanary is using the copy saved on 12-03 21:40. The damaged file is kept as settings.json.damaged.",
          ja: "壊れていました。12月3日 21:40 に保存した控えを使っています。壊れたファイルは settings.json.damaged として残してあります。",
        },
        action: "settings",
      }
    : clearPart("settings", "Read without a problem", "問題なく読めました"),
  clearPart("baseline", "Read without a problem", "問題なく読めました"),
  clearPart("timeline", "Read without a problem", "問題なく読めました"),
  clearPart("data_folder", "Can be written", "書き込めます"),
];

const crashList: CrashList = {
  records: [
    { format: 1, at: "2026-12-03T21:14:00+09:00", app_version: "0.5.0", os: "Windows 11 (26100)", stage: "reading", message: "index out of bounds", location: "crates/core/src/probe.rs:120" },
    { format: 1, at: "2026-11-28T09:02:00+09:00", app_version: "0.4.0", os: "Windows 11 (26100)", stage: "starting", message: "could not start", location: null },
  ],
  unreadable: 0,
};

export const selfReport = (): SelfReport => ({
  check: { checked_at: "2026-12-04T12:00:00+09:00", parts },
  notices:
    scene === "crashed"
      ? [
          {
            kind: "crashed",
            title: { en: "Livecanary stopped unexpectedly", ja: "Livecanaryが予期せず止まりました" },
            text: { en: "On 12-03 21:14. A record was kept on this PC. Nothing was sent.", ja: "12月3日 21:14 です。記録をこのPCに残しました。どこにも送っていません。" },
            action: "crash",
          },
        ]
      : scene === "damaged"
        ? [
            {
              kind: "file",
              title: { en: "The settings file was damaged", ja: "設定のファイルが壊れていました" },
              text: { en: "Livecanary is using the copy saved on 12-03 21:40. The checks below are not affected.", ja: "12月3日 21:40 に保存した控えを使っています。下の点検には影響ありません。" },
              action: "selfcheck",
            },
          ]
        : [],
  crash_records: scene === "crashed" ? crashList.records.length : 0,
});
export const crashes = (): CrashList => (scene === "crashed" ? crashList : { records: [], unreadable: 0 });
export const exportRecords = (): string => "livecanary-records-20261204-120000.txt";

// ---- The graphs of the PC: 30 minutes, one point every 5 seconds, up to 14:40 ----

const loadScene = params.get("load");

function random(seed: number) {
  let s = seed;
  return () => {
    s = (s + 0x6d2b79f5) | 0;
    let x = Math.imul(s ^ (s >>> 15), 1 | s);
    x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
  };
}

function series(seed: number, base: number, wobble: number, shape: (i: number) => number = () => 0): number[] {
  const r = random(seed);
  let drift = 0;
  return Array.from({ length: 361 }, (_, i) => {
    drift = drift * 0.9 + (r() - 0.5) * wobble;
    return Math.max(0, base + drift + shape(i));
  });
}

export const load = (): LoadView => {
  const end = Date.parse("2026-12-04T14:40:00+09:00");
  // Written in Japan time whatever the time zone of the browser, as the app writes local time.
  const at = (i: number) => `${new Date(end - (360 - i) * 5000 + 9 * 3600_000).toISOString().slice(0, 19)}+09:00`;
  // Nimbus Audio 8 dropped out at 14:32:10 (point 266): the upload dips for about 40 seconds.
  const dip = (i: number) => (i >= 266 && i < 274 ? -4.1 : 0);
  const sending = series(1, 6.2, 0.5, dip);
  const receiving = series(2, 0.6, 0.4);
  const cpu = series(3, 42, 9, (i) => (i >= 264 && i < 276 ? 14 : 0));
  const gpu = series(4, 51, 8);
  const memory = series(5, 58, 0.6, (i) => (i * 5) / 361);
  const mac = loadScene === "mac";
  const points: LoadPoint[] =
    loadScene === "starting"
      ? []
      : sending.map((_, i) => ({
          at: at(i),
          sending: sending[i],
          receiving: receiving[i],
          cpu: Math.min(cpu[i], 100),
          gpu: mac ? null : Math.min(gpu[i], 100),
          memory: Math.min(memory[i], 100),
        }));
  return {
    every_seconds: 5,
    points,
    missing: { network: null, cpu: null, gpu: mac ? "macOS has no documented way to read GPU use" : null, memory: null },
    memory_approximate: mac,
  };
};

const madeUpRelease = (version: string) => ({
  version,
  published: "2026-12-10",
  page: `https://github.com/kajisho5/Livecanary/releases/tag/v${version}`,
  file: `Livecanary_${version}_x64-setup.exe`,
});

export const update = (): UpdateView => {
  const outcomes: Record<string, Outcome> = {
    newer: { kind: "newer", release: madeUpRelease("0.9.0"), major: false },
    major: { kind: "newer", release: madeUpRelease("1.0.0"), major: true },
    none: { kind: "none_published" },
    failed: { kind: "failed", why: "could not reach GitHub: timed out" },
  };
  const asked = current.updates === "allowed" && updateScene !== "first";
  const live = report().live || report().recording;
  return {
    consent: current.updates,
    current: "0.8.0",
    os: "windows",
    looking: false,
    last_at: asked ? "2026-12-11T11:02:00+09:00" : null,
    outcome: asked ? (outcomes[updateScene ?? ""] ?? { kind: "up_to_date" }) : { kind: "not_yet" },
    quiet: live,
    wait: current.updates !== "allowed" ? "not_allowed" : live ? "on_air" : null,
  };
};

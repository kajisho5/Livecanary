// Design preview data, used only when the window is opened in a plain browser during
// development (`npm run dev`). It is not included in the app. Every device name is made up.
// Choose a scene with ?scene=check|clear|alert|waiting and a language with ?lang=ja.

import type { Finding, Report, Row, Settings, TimelineEvent } from "../types";

const params = new URLSearchParams(window.location.search);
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

const dropped: TimelineEvent = {
  at: "2026-12-04T14:32:10+09:00",
  kind: "device_removed",
  level: "critical",
  text: { en: "Nimbus Audio 8 dropped out", ja: "Nimbus Audio 8 が切れました" },
  device: "Nimbus Audio 8",
  clue: null,
};

const events: TimelineEvent[] = [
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
      ja: "先にOSから機材が見えなくなり、その後OBSが見失っています。機材・ケーブル・差し込み口の側の可能性が高いです。",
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
  obs_version: "33.0.1",
  live: false,
  recording: false,
  rows: [
    row("compat", "no_data", "No rule covers your devices yet (2 in use by OBS)", "お使いの機材に当てはまるルールがまだありません（OBSで使用中 2 台）"),
    row("settings", "clear", "Nothing found by the 3 rules that apply here", "ここに当てはまるルール 3 件では、何も見つかりませんでした"),
    row("signs", "clear", "No audio lag in the OBS log. Other signs are not watched in this version.", "OBSのログに音声の遅れはありません。ほかの予兆は、このバージョンではまだ見ていません。"),
    row("incidents", "clear", "Nothing has dropped out", "切断や停止はありません"),
    row("changes", "clear", "Same as your saved baseline", "保存した基準から変わっていません"),
  ],
  devices,
  unknown: [{ key: "obs.reconnect", why: "not written in the current OBS profile" }],
  rules_date: "2026-12-04",
  baseline_at: "2026-12-03T21:40:00+09:00",
};

const withRow = (r: Report, next: Row): Report => ({ ...r, rows: r.rows.map((x) => (x.id === next.id ? next : x)) });

const scenes: Record<string, Report> = {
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
  alert: {
    ...withRow(base, row("incidents", "alert", dropped.text.en, dropped.text.ja, { events: [dropped, events[3]] })),
    state: "alert",
    live: true,
  },
  waiting: {
    ...withRow(base, row("changes", "no_data", "No baseline saved yet", "比べる基準がまだ保存されていません")),
    state: "waiting",
    obs_running: false,
    baseline_at: null,
  },
};

let current: Settings = { language: params.get("lang") === "ja" ? "ja" : "en", language_chosen: true, show_alerts_while_live: false, autostart: true };

export const report = (): Report => scenes[scene] ?? scenes.check;
export const timeline = (): TimelineEvent[] => (scene === "waiting" ? [] : events);
export const saveBaseline = (): Report => report();
export const settings = (): Settings => current;
export const setSettings = (next: Settings): Settings => (current = next);

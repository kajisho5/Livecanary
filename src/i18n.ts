import type { CrashStage, Lang, PartId, RowId, RowStatus, State } from "./types";

const words = {
  obsNotRunning: { en: "OBS is not running", ja: "OBSは起動していません" },
  live: { en: "Live", ja: "配信中" },
  notLive: { en: "Not live", ja: "配信していません" },
  liveNotKnown: { en: "Live or not: not known", ja: "配信中か分かりません" },
  howToFix: { en: "How to fix", ja: "直し方を見る" },
  openSettings: { en: "Open settings", ja: "設定を開く" },
  source: { en: "Source", ja: "根拠" },
  seeTimeline: { en: "See timeline", ja: "記録を見る" },
  seeChanges: { en: "See what changed", ja: "違いを見る" },
  saveBaseline: { en: "Save this as the baseline", ja: "今の状態を基準として保存" },
  keepAsBaseline: { en: "Keep today as the new baseline", ja: "今日を新しい基準にする" },
  back: { en: "Back", ja: "戻る" },
  timeline: { en: "Timeline", ja: "記録" },
  settings: { en: "Settings", ja: "設定" },
  details: { en: "What was read", ja: "読み取った内容" },
  notGuarantee: { en: "Clear is not a guarantee", ja: "「問題なし」は安全の保証ではありません" },
  rules: { en: "Rules", ja: "ルール" },
  checkedAt: { en: "Checked at", ja: "確かめた時刻" },
  namedInLog: { en: "Named in the OBS log", ja: "OBSのログに名前がある機材" },
  driverNotRead: { en: "driver version not read", ja: "ドライバーのバージョンは読めていません" },
  couldNotRead: { en: "could not be read", ja: "件は読み取れませんでした" },
  youDoThis: {
    en: "You do this yourself. Livecanary never changes a setting for you.",
    ja: "操作はご自身で行います。Livecanaryが設定を変えることはありません。",
  },
  checked: { en: "Checked", ja: "確認日" },
  rule: { en: "Rule", ja: "ルール" },
  staleRule: {
    en: "This rule has not been re-checked for over a year.",
    ja: "このルールは1年以上再確認されていません。",
  },
  changesKicker: { en: "Compared with", ja: "比べた基準" },
  was: { en: "Was", ja: "前" },
  now: { en: "Now", ja: "今" },
  noChanges: { en: "Nothing differs from your baseline.", ja: "基準から変わった点はありません。" },
  baselineLocal: { en: "Saved on this PC only. No stream key.", ja: "このPCにだけ保存します。配信キーは含みません" },
  timelineTitle: { en: "What happened, and when", ja: "何が、いつ起きたか" },
  timelineEmpty: { en: "Nothing recorded yet.", ja: "まだ記録はありません。" },
  keptLocal: { en: "Kept on this PC only, for 30 days", ja: "このPCにだけ30日間残します" },
  clue: { en: "Clue", ja: "手がかり" },
  whileLive: { en: "While you are live", ja: "配信中の表示" },
  trayOnly: { en: "Tray icon only", ja: "トレイのアイコンだけ" },
  trayOnlySub: {
    en: "Nothing appears on screen, so nothing reaches your viewers.",
    ja: "画面には何も出さないので、視聴者に映り込みません。",
  },
  alsoAlerts: { en: "Also show alerts", ja: "異常のときは画面にも出す" },
  alsoAlertsSub: { en: "Only when something has gone wrong right now.", ja: "今まさに異常が起きたときだけ出します。" },
  quietObsOpen: { en: "Keep quiet while OBS is open", ja: "OBSを開いているあいだは出さない" },
  quietObsOpenSub: {
    en: "A stream from a plugin is not in OBS's log, so Livecanary cannot tell that it is live. While OBS is open, the window does not come up by itself and no new version is looked for. The tray icon still changes. When the window was kept down while OBS was open or while you were live, it comes up once when OBS is closed (also with this setting off).",
    ja: "プラグインからの配信はOBSのログに残らないので、配信中だと分かりません。オンにすると、OBSを開いているあいだは窓を自分からは出さず、新しいバージョンも確認しません。トレイのアイコンは変わります。OBSを開いているあいだや配信中に窓を出さなかったときは、OBSを閉じたときに一度だけ出します（この設定がオフでも）。",
  },
  general: { en: "General", ja: "全般" },
  autostart: { en: "Start with this PC", ja: "PCの起動時に自動で始める" },
  autostartSub: { en: "Sits in the tray.", ja: "トレイに常駐します。" },
  language: { en: "Language", ja: "言語" },
  readOnly: { en: "Read-only. Changes nothing.", ja: "読み取り専用です。何も変えません" },
  devicesUsed: { en: "Used by OBS", ja: "OBSで使用中" },
  devicesOther: { en: "Other devices", ja: "そのほかの機材" },
  notRead: { en: "Could not be read", ja: "読み取れなかったもの" },
  listNotRead: { en: "The device list could not be read.", ja: "機材の一覧を読み取れませんでした。" },
  driver: { en: "driver", ja: "ドライバー" },
  nothingHere: { en: "Nothing here.", ja: "ありません。" },
  loading: { en: "Reading…", ja: "読み取り中…" },
  failed: { en: "Livecanary could not read this PC.", ja: "このPCを読み取れませんでした。" },
  notSaved: { en: "Livecanary could not save this.", ja: "保存できませんでした。" },
  retry: { en: "Try again", ja: "もう一度試す" },
  thirdParty: {
    en: "Livecanary is a third-party tool. It is not made by or affiliated with the OBS Project.",
    ja: "Livecanaryは第三者が作ったツールです。OBS Projectとは関係ありません。",
  },
  seeRecord: { en: "See the record", ja: "記録を見る" },
  seeSelfCheck: { en: "See self-check", ja: "自己点検を見る" },
  trouble: { en: "If something goes wrong", ja: "うまく動かないとき" },
  crashLink: { en: "Crash records", ja: "落ちたときの記録" },
  selfLink: { en: "Self-check", ja: "自己点検" },
  crashTitle: { en: "Crash records", ja: "落ちたときの記録" },
  crashLead: {
    en: "When Livecanary stops unexpectedly, it writes down what it was doing. The records stay on this PC.",
    ja: "Livecanaryが予期せず止まると、そのとき何をしていたかを書き残します。記録はこのPCに残ります。",
  },
  noCrashes: { en: "No records.", ja: "記録はありません。" },
  unreadableRecords: { en: "record file(s) could not be read and are not listed.", ja: "件の記録はファイルを読めなかったので、ここには出していません。" },
  holds: { en: "What a record holds", ja: "記録に入るもの" },
  holds1: {
    en: "The time, the Livecanary version, the OS version, the part that stopped and the error text.",
    ja: "時刻、Livecanaryのバージョン、OSのバージョン、止まった部分、エラーの文。",
  },
  holds2: {
    en: "The error text can hold folder names and device names from this PC, and a folder name can include your user name. Read the file before you give it to anyone.",
    ja: "エラーの文にはこのPCのフォルダーや機材の名前が入ることがあります。フォルダーの名前には、ユーザー名が含まれることがあります。人に渡す前に、ファイルの中身を読んでください。",
  },
  holds3: { en: "No stream key. Livecanary never reads it.", ja: "配信キーは入りません。Livecanaryは配信キーを読みません。" },
  exportFile: { en: "Export to a file", ja: "ファイルに書き出す" },
  exported: {
    en: "Written into Livecanary's exports folder, and the folder was opened. The file:",
    ja: "Livecanaryの exports フォルダーに書き出して、フォルダーを開きました。ファイル：",
  },
  neverSent: { en: "Never sent anywhere", ja: "どこにも送りません" },
  kept30: { en: "Kept for 30 days", ja: "30日間残します" },
  selfTitle: { en: "Self-check", ja: "自己点検" },
  reviewSettings: { en: "Review settings", ja: "設定を確かめる" },
  sending: { en: "Sending", ja: "上り" },
  receiving: { en: "Receiving", ja: "下り" },
  memory: { en: "Memory", ja: "メモリ" },
  unknownValue: { en: "Unknown", ja: "分かりません" },
  last10: { en: "The last 10 minutes", ja: "直近10分" },
  see30: { en: "See 30 minutes", ja: "30分のグラフを見る" },
  loadStarting: { en: "Starting to read the numbers.", ja: "数字を読み始めたところです。" },
  loadTitle: { en: "What this PC is doing", ja: "PCの様子" },
  loadLead: { en: "The last 30 minutes. Read from the OS every 5 seconds.", ja: "直近30分。5秒ごとにOSの数字を読んでいます。" },
  highest: { en: "Highest", ja: "いちばん高いとき" },
  scale: { en: "Scale", ja: "目盛り" },
  numberNotRead: { en: "This number could not be read", ja: "この数字は読めませんでした" },
  approximate: { en: "approximate", ja: "おおよそ" },
  sendingNote: {
    en: "Sending and receiving are what the whole PC moves now, not what your line can carry.",
    ja: "上りと下りはこのPC全体でいま送っている量と受け取っている量です。回線の上限ではありません。",
  },
  memoryNote: {
    en: "On this PC, memory is worked out by Livecanary from the counts the OS gives, so it is approximate.",
    ja: "このPCでは、OSが出す数からLivecanaryがメモリの値を計算しています。そのため、おおよその値です。",
  },
  kept30min: { en: "Kept for 30 minutes", ja: "30分だけ残します" },
  updates: { en: "Updates", ja: "更新" },
  checkUpdates: { en: "Look for new versions", ja: "新しいバージョンを確認する" },
  checkUpdatesSub: {
    en: "Once a day, and never while you are live or recording. Livecanary asks GitHub only whether there is a newer version, and downloads no update. GitHub sees this PC's IP address, as it does for any web page. Nothing about this PC is sent.",
    ja: "1日1回です。配信中と録画中は確認しません。GitHubに新しいバージョンがあるかを聞くだけで、更新のファイルは受け取りません。ふつうのWebページと同じく、このPCのIPアドレスがGitHubに伝わります。PCの情報は送りません。",
  },
  checkNow: { en: "Look now", ja: "いま確認する" },
  looking: { en: "Asking GitHub…", ja: "GitHubに問い合わせています…" },
  firstTitle: { en: "Livecanary can now look for new versions", ja: "新しいバージョンを確認できるようになりました" },
  firstSub: {
    en: "Once a day it asks GitHub whether there is a newer version. Never while you are live or recording. It downloads no update. Nothing has been asked yet.",
    ja: "1日1回、新しいバージョンがあるかをGitHubに問い合わせます。配信中と録画中は問い合わせません。更新のファイルは受け取りません。まだ一度も問い合わせていません。",
  },
  allow: { en: "Allow", ja: "許可する" },
  turnOff: { en: "Turn off", ja: "オフにする" },
  seeUpdate: { en: "See update", ja: "内容を見る" },
  howToInstall: { en: "How to install it", ja: "入れ方" },
  step1: {
    en: "Open the release page and download the installer for this PC:",
    ja: "公開ページを開いて、このPC用のインストーラーを受け取ります。",
  },
  step2: { en: "Quit Livecanary from its tray icon.", ja: "トレイのアイコンから Livecanary を終了します。" },
  step3Windows: {
    en: "Open the installer. Your settings, baseline and timeline stay as they are.",
    ja: "インストーラーを開いて入れます。設定、基準、記録はそのまま残ります。",
  },
  step3Mac: {
    en: "Open the .dmg and replace Livecanary in Applications. Your settings, baseline and timeline stay as they are.",
    ja: ".dmg を開いて、Livecanary を「アプリケーション」へ入れ替えます。設定、基準、記録はそのまま残ります。",
  },
  openRelease: { en: "Open the release page", ja: "公開ページを開く" },
  releaseNotes: {
    en: "What changed is in the release notes on that page (in English).",
    ja: "変わることは、公開ページのリリースノートに書いてあります（英語）。",
  },
  majorNote: {
    en: "This is a major version. It can change how things work. Read the release notes before you install it.",
    ja: "メジャーバージョンです。動きが大きく変わることがあります。入れる前にリリースノートを読んでください。",
  },
  nothingSent: { en: "Nothing about this PC is sent", ja: "PCの情報は送りません" },
  noDownload: { en: "Downloads no update", ja: "更新のファイルは受け取りません" },
  waitOnAir: { en: "Not while you are live or recording.", ja: "配信中と録画中は確認しません。" },
  waitOnAirNotKnown: {
    en: "Not now: whether you are live or recording could not be read.",
    ja: "配信中か録画中かを読み取れていないので、いまは確認しません。",
  },
  waitObsOpen: { en: "Not while OBS is open (your setting).", ja: "OBSを開いているあいだは確認しません（設定）。" },
  waitSettingsCopy: {
    en: "Not until the settings are reviewed (see the self-check).",
    ja: "設定を確かめるまでは確認しません（自己点検を見てください）。",
  },
} as const;

export type Word = keyof typeof words;
export const t = (lang: Lang, key: Word): string => words[key][lang];

export const rowName: Record<RowId, { en: string; ja: string }> = {
  compat: { en: "Devices and drivers", ja: "機材とドライバー" },
  settings: { en: "Settings", ja: "設定" },
  signs: { en: "Early signs", ja: "予兆" },
  incidents: { en: "Incidents today", ja: "今日の異常" },
  changes: { en: "Changes", ja: "前回との違い" },
};

export const partName: Record<PartId, { en: string; ja: string }> = {
  fonts: { en: "Built-in fonts", ja: "同梱の書体" },
  rules: { en: "Rules", ja: "ルール" },
  settings: { en: "Settings file", ja: "設定のファイル" },
  baseline: { en: "Baseline", ja: "基準" },
  timeline: { en: "Timeline", ja: "記録" },
  data_folder: { en: "Data folder", ja: "データのフォルダー" },
  looking: { en: "Looking at this PC", ja: "PCを読む処理" },
  window: { en: "Window", ja: "窓" },
};

export const crashStage: Record<CrashStage, { en: string; ja: string }> = {
  starting: { en: "Stopped while starting", ja: "起動の途中で止まりました" },
  reading: { en: "Stopped while reading this PC", ja: "PCを読んでいる途中で止まりました" },
  judging: { en: "Stopped while judging what was read", ja: "読んだ内容を判定している途中で止まりました" },
  saving: { en: "Stopped while saving its own files", ja: "自分のファイルを保存している途中で止まりました" },
  other: { en: "Stopped unexpectedly", ja: "予期せず止まりました" },
};

export const statusLabel: Record<RowStatus, { en: string; ja: string }> = {
  clear: { en: "Clear", ja: "問題なし" },
  check: { en: "Needs a look", ja: "要確認" },
  alert: { en: "Problem", ja: "異常" },
  no_data: { en: "Not known", ja: "情報なし" },
};

/** The link to the devices the checklist does not list. */
export function moreDevices(lang: Lang, n: number): string {
  return lang === "ja" ? `ほか ${n} 台` : `${n} more`;
}

export function headline(lang: Lang, state: State, toCheck: number): string {
  if (state === "alert") return lang === "ja" ? "今、問題が起きています" : "A problem right now";
  if (state === "check")
    return lang === "ja"
      ? `見てほしい点が${toCheck}つ`
      : toCheck === 1
        ? "One thing to look at"
        : `${toCheck} things to look at`;
  if (state === "waiting") return lang === "ja" ? "OBSの起動を待っています" : "Waiting for OBS";
  return lang === "ja" ? "見てほしい点はありません" : "Nothing to look at";
}

export function selfLead(lang: Lang, at: string): string {
  const when = dayAndClock(at, lang);
  return lang === "ja" ? `Livecanary自身の状態です（${when}）。` : `Livecanary's own parts and files, as of ${when}.`;
}

export function clock(at: string): string {
  const m = /T(\d{2}:\d{2})/.exec(at);
  return m ? m[1] : at;
}

/** The date alone, written as in the window's other dates. */
export function day(at: string, lang: Lang): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(at);
  if (!m) return at;
  return lang === "ja" ? `${Number(m[2])}月${Number(m[3])}日` : `${m[1]}-${m[2]}-${m[3]}`;
}

export function dayAndClock(at: string, lang: Lang): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}:\d{2})/.exec(at);
  if (!m) return at;
  return lang === "ja" ? `${Number(m[2])}月${Number(m[3])}日 ${m[4]}` : `${m[1]}-${m[2]}-${m[3]} ${m[4]}`;
}

import type { Lang, RowId, RowStatus, State } from "./types";

const words = {
  preflight: { en: "PREFLIGHT", ja: "本番前の点検" },
  onAir: { en: "ON AIR", ja: "配信中" },
  obsNotRunning: { en: "OBS NOT RUNNING", ja: "OBSは起動していません" },
  live: { en: "LIVE", ja: "配信中" },
  notLive: { en: "NOT LIVE", ja: "配信していません" },
  howToFix: { en: "How to fix", ja: "直し方を見る" },
  openSettings: { en: "Open settings", ja: "設定を開く" },
  source: { en: "Source", ja: "根拠" },
  seeTimeline: { en: "See timeline", ja: "記録を見る" },
  seeChanges: { en: "See what changed", ja: "違いを見る" },
  saveBaseline: { en: "Save this as the baseline", ja: "今の状態を基準として保存" },
  keepAsBaseline: { en: "Keep today as the new baseline", ja: "今日を新しい基準にする" },
  back: { en: "Back to checklist", ja: "点検表に戻る" },
  timeline: { en: "Timeline", ja: "記録" },
  settings: { en: "Settings", ja: "設定" },
  details: { en: "What was read", ja: "読み取った内容" },
  notGuarantee: { en: "Fine so far is not a guarantee.", ja: "「問題なし」は安全の保証ではありません" },
  rules: { en: "Rules", ja: "ルール" },
  noRuleFor: { en: "No rule yet for", ja: "ルール未登録" },
  couldNotRead: { en: "could not be read", ja: "件は読み取れませんでした" },
  howToFixKicker: { en: "HOW TO FIX", ja: "直し方" },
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
  changesKicker: { en: "CHANGES / SINCE", ja: "前回との違い / 基準" },
  was: { en: "WAS", ja: "前" },
  now: { en: "NOW", ja: "今" },
  noChanges: { en: "Nothing differs from your baseline.", ja: "基準から変わった点はありません。" },
  baselineLocal: { en: "Saved on this PC only. No stream key.", ja: "このPCにだけ保存します。配信キーは含みません" },
  timelineKicker: { en: "TIMELINE", ja: "記録" },
  timelineTitle: { en: "What happened, and when", ja: "何が、いつ起きたか" },
  timelineEmpty: { en: "Nothing recorded yet.", ja: "まだ記録はありません。" },
  keptLocal: { en: "Kept on this PC only, for 30 days", ja: "このPCにだけ30日間残します" },
  clue: { en: "CLUE", ja: "手がかり" },
  whileLive: { en: "WHILE YOU ARE LIVE", ja: "配信中の表示" },
  trayOnly: { en: "Tray icon only", ja: "トレイのアイコンだけ" },
  trayOnlySub: {
    en: "Nothing appears on screen, so nothing reaches your viewers.",
    ja: "画面には何も出さないので、視聴者に映り込みません。",
  },
  alsoAlerts: { en: "Also show alerts", ja: "異常のときは画面にも出す" },
  alsoAlertsSub: { en: "Only when something has gone wrong right now.", ja: "今まさに異常が起きたときだけ出します。" },
  general: { en: "GENERAL", ja: "全般" },
  autostart: { en: "Start with this PC", ja: "PCの起動時に自動で始める" },
  autostartSub: { en: "Sits in the tray.", ja: "トレイに常駐します。" },
  language: { en: "Language", ja: "言語" },
  readOnly: { en: "Read-only. Changes nothing.", ja: "読み取り専用です。何も変えません" },
  detailsKicker: { en: "WHAT WAS READ", ja: "読み取った内容" },
  devicesUsed: { en: "USED BY OBS", ja: "OBSで使用中" },
  devicesOther: { en: "OTHER DEVICES", ja: "そのほかの機材" },
  notRead: { en: "COULD NOT BE READ", ja: "読み取れなかったもの" },
  driver: { en: "driver", ja: "ドライバー" },
  nothingHere: { en: "Nothing here.", ja: "ありません。" },
  loading: { en: "Reading…", ja: "読み取り中…" },
  failed: { en: "Livecanary could not read this PC.", ja: "このPCを読み取れませんでした。" },
  retry: { en: "Try again", ja: "もう一度試す" },
  thirdParty: {
    en: "Livecanary is a third-party tool. It is not made by or affiliated with the OBS Project.",
    ja: "Livecanaryは第三者が作ったツールです。OBS Projectとは関係ありません。",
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

export const statusLabel: Record<RowStatus, { en: string; ja: string }> = {
  clear: { en: "CLEAR", ja: "問題なし" },
  check: { en: "CHECK", ja: "要確認" },
  alert: { en: "ALERT", ja: "異常" },
  no_data: { en: "NO DATA", ja: "情報なし" },
};

export function headline(lang: Lang, state: State, toCheck: number): string {
  if (state === "alert") return lang === "ja" ? "今、問題が起きています" : "One problem right now";
  if (state === "check")
    return lang === "ja"
      ? `見てほしい点が${toCheck}つ`
      : toCheck === 1
        ? "One thing to look at"
        : `${toCheck} things to look at`;
  if (state === "waiting") return lang === "ja" ? "OBSの起動を待っています" : "Waiting for OBS";
  return lang === "ja" ? "今のところ問題なし" : "All clear so far";
}

export function clock(at: string): string {
  const m = /T(\d{2}:\d{2})/.exec(at);
  return m ? m[1] : at;
}

export function dayAndClock(at: string, lang: Lang): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}:\d{2})/.exec(at);
  if (!m) return at;
  return lang === "ja" ? `${Number(m[2])}月${Number(m[3])}日 ${m[4]}` : `${m[1]}-${m[2]}-${m[3]} ${m[4]}`;
}

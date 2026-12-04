// The words of the landing page mock-ups. Not part of the app. Most sentences come from the README,
// which has already been reviewed; the few new ones are marked "new".

import type { Lang } from "../../types";

export type W = Record<Lang, string>;

export const w = {
  // new
  title: {
    en: "Hear about the weak spots of your streaming PC before you go live",
    ja: "トラブルになりやすい点を、本番の前に知らせます",
  },
  lead: {
    en: "Livecanary sits in the tray and reads OBS Studio and your PC. It changes no settings, sends nothing about your PC, and never reads your stream key.",
    ja: "トレイに常駐して OBS Studio とPCを読み取る、配信PCのための読み取り専用の「カナリア」です。設定は変えません。PCの情報は送りません。配信キーも読みません。",
  },
  windows: { en: "Download for Windows", ja: "Windows 用をダウンロード" },
  windowsSub: { en: "Windows (64-bit)", ja: "Windows（64ビット）" },
  mac: { en: "Download for Mac", ja: "Mac 用をダウンロード" },
  macSub: { en: "macOS (Apple silicon)", ja: "macOS（Appleシリコン）" },
  // new
  early: {
    en: "Version 0.8.0, an early build. Not yet tried on a real streaming PC. The apps are not signed.",
    ja: "バージョン 0.8.0、試作の段階です。実際の配信PCではまだ試していません。アプリに署名がありません。",
  },
  checksTitle: { en: "Five checks, read from the top", ja: "上から順に読む、5行の点検表" },
  checks: [
    {
      en: ["Devices and drivers", "Known problems with your OBS version and devices. There are no rules for this yet, so for now it always says that no rule applies."],
      ja: ["機材とドライバー", "OBSのバージョンと機材の組み合わせにある、既知の問題。相性のルールがまだ無いため、いまは「当てはまるルールがまだありません」と出します。"],
    },
    {
      en: ["Settings", "PC and OBS settings that do not suit a live show: USB power saving, audio enhancements, exclusive mode, the recording format."],
      ja: ["設定", "本番に向かないPCやOBSの設定。USBの省電力、オーディオ拡張機能、排他モード、録画の形式を見ます。"],
    },
    {
      en: ["Warning signs", "What is slowly getting worse. For now, audio falling behind in the OBS log, with graphs of your PC's numbers."],
      ja: ["予兆", "じわじわ悪くなっているもの。いまはOBSのログから読む音声の遅れです。PCの数字のグラフも出します。"],
    },
    {
      en: ["Today's incidents", "A device disappeared, or OBS stopped while live, with a clue to which went first."],
      ja: ["今日の異常", "機材が見えなくなった、配信中にOBSが止まった。どちらが先に崩れたかの手がかりも出します。"],
    },
    {
      en: ["Changes since last time", "What changed since the baseline you saved, such as the rehearsal the day before."],
      ja: ["前回との違い", "保存した基準（前日のリハーサルなど）から変わった点。"],
    },
  ] as Record<Lang, [string, string]>[],
  // new
  unknownTitle: { en: "What it cannot read, it says so", ja: "読めなかったことは、そのまま伝えます" },
  unknown: {
    en: "Every fact is either confirmed, with how, or not known. When a rule needs a fact that could not be read, the screen says it could not read it, never that all is well.",
    ja: "事実は1つずつ「確認できた（どう確かめたか）」か「分からなかった」に分けます。必要な事実が読めなかったときは「読み取れませんでした」と出し、「問題なし」とは出しません。",
  },
  statesTitle: { en: "No colour when nothing is wrong", ja: "何も見つかっていないときは、色を出しません" },
  states: {
    en: "Amber is something to look at before you go live. Red is a problem happening now. The device names are made up.",
    ja: "アンバーは本番の前に確認してほしい点、赤は今起きている問題を表します。機材名は架空のものです。",
  },
  neverTitle: { en: "What it never does", ja: "絶対にしないこと" },
  never: [
    { en: ["Change settings", "It shows how to fix a setting and opens the settings screen. You make the change."], ja: ["設定を変えません", "直し方を見せ、設定画面を開くところまでです。変えるのは利用者です。"] },
    {
      en: ["Send anything about your PC", "Once a day, after you allow it, it asks GitHub whether a newer version is out. Never while you are live or recording."],
      ja: ["PCの情報を送りません", "通信は、許可したあとに1日1回、新しいバージョンがあるかをGitHubに聞くことだけです。配信中と録画中は聞きません。"],
    },
    { en: ["Read your stream key", "It never opens the OBS file that holds it (service.json)."], ja: ["配信キーを読みません", "配信キーが入っているOBSのファイル（service.json）は開きません。"] },
    { en: ["Open your devices", "It reads names and driver details only, so it never fights OBS for a device."], ja: ["機材を開きません", "読むのは名前とドライバーの情報だけです。OBSと機材を取り合いません。"] },
    { en: ["Show anything while you are live", "Only the tray icon changes, unless you choose to see problems."], ja: ["配信中は画面に何も出しません", "トレイのアイコンだけが変わります。設定で選んだときだけ、異常を出します。"] },
  ] as Record<Lang, [string, string]>[],
  installTitle: { en: "Install", ja: "入れ方" },
  install: {
    en: "New versions come out as pre-releases first and become the latest 3 days later. Windows shows a SmartScreen warning because the installer is not signed. The Mac app is not notarized by Apple.",
    ja: "新しいバージョンはまず「プレリリース」として出し、3日後に「最新」にします。インストーラーに署名が無いので、WindowsはSmartScreenの警告を出します。Mac用はAppleの公証を受けていません。",
  },
  noIntel: { en: "There is no build for Intel Macs or Linux.", ja: "IntelのMac用とLinux用はありません。" },
  source: { en: "Source code on GitHub", ja: "GitHubのソースコード" },
  notObs: {
    en: "Livecanary is a third-party tool. It is not made, endorsed or affiliated with the OBS Project. “OBS” and “OBS Studio” are names of the OBS Project's software.",
    ja: "Livecanary は第三者が作ったツールです。OBS Project が作ったものではなく、公認も提携もありません。「OBS」と「OBS Studio」は、OBS Project のソフトの名前です。",
  },
  license: { en: "MIT License", ja: "MITライセンス" },
  other: { en: "日本語", ja: "English" },
} as const;

export const say = (lang: Lang, word: W): string => word[lang];

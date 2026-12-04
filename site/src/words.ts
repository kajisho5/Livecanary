// The words of the landing page, in English and Japanese. Most sentences come from the README.

import type { Lang } from "../../src/types";
// The app's version, from the same file the release reads, so this page never names an old one.
import { version } from "../../package.json";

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
  macSub: { en: "macOS (Apple silicon and Intel)", ja: "macOS（AppleシリコンとIntel）" },
  // new
  early: {
    en: `Free and open source (MIT License). Version ${version} has not yet been tried on a real streaming PC, and the Windows installer is not signed.`,
    ja: `無料で使えます（MITライセンスのオープンソース）。バージョン ${version} は、実際の配信PCではまだ試していません。Windows用のインストーラーには署名がありません。`,
  },
  whenTitle: { en: "For moments like these", ja: "こんなときのために" },
  when: [
    {
      en: ["A capture device, camera or audio interface drops out", "With USB power saving on, Windows may stop a USB device while it is idle, which can disconnect it. Livecanary tells you when it is on and shows how to turn it off."],
      ja: ["キャプチャー機器、カメラ、オーディオ機器の接続が切れる", "USBの省電力が有効だと、使っていない間にWindowsがUSB機器を止めることがあり、接続が切れる原因になります。有効なときに知らせ、オフにする手順を見せます。"],
    },
    {
      en: ["Your PC audio gets quiet on stream during a call", "Windows can turn other sounds down while it detects a call, including the PC audio OBS captures. Livecanary tells you when it is set to turn sounds down or off."],
      ja: ["通話を始めると、配信に乗るPCの音が小さくなる", "Windowsは通話などを検知すると、ほかの音を小さくするか消します。OBSが取り込むPCの音も、小さくなったり消えたりすることがあります。小さくする、または消す設定になっていれば知らせます。"],
    },
    {
      en: ["Another app takes over the sound device OBS uses", "When a device lets apps take it for themselves (exclusive mode), OBS's sound on it can stop. Livecanary names the devices that allow it."],
      ja: ["ほかのアプリを開くと、OBSの音が止まる", "機材をアプリが独り占めできる設定（排他モード）だと、OBSがその機材で鳴らしている音や録っている音が止まることがあります。当てはまる機材の名前を出します。"],
    },
    {
      en: ["A recording will not open after a crash", "If OBS or the PC stops while recording, a plain MP4 can become unreadable. Livecanary tells you when OBS records to plain MP4."],
      ja: ["PCが止まったあと、録画のファイルが開けない", "録画の途中でOBSやPCが止まると、ふつうのMP4は開けなくなることがあります。録画がふつうのMP4で保存される設定なら知らせます。"],
    },
    {
      en: ["It worked at yesterday's rehearsal", "Save the state after a rehearsal. Before the show, Livecanary shows what changed since: devices, how they are connected, the OS, the OBS version and more."],
      ja: ["昨日のリハーサルでは大丈夫だった", "リハーサルのあとに今の状態を保存しておくと、本番の前に、そこから変わった点を出します。機材とそのつなぎ方、OSの更新、OBSのバージョンなどです。"],
    },
  ] as Record<Lang, [string, string]>[],
  checksTitle: { en: "Five checks, read from the top", ja: "上から順に読む、5行の点検表" },
  checks: [
    {
      en: ["Devices and drivers", "The devices named in the OBS log, with their driver versions. There are no rules for known problems with devices yet, and it says so."],
      ja: ["機材とドライバー", "OBSのログに名前がある機材と、そのドライバーのバージョン。機材の既知の問題のルールはまだ無く、そのことも出します。"],
    },
    {
      en: ["Settings", "PC and OBS settings that do not suit a live show: USB power saving, Windows sound settings, Wi-Fi, a restart Windows is waiting for, the recording format."],
      ja: ["設定", "本番に向かないPCやOBSの設定。USBの省電力、Windowsの音の設定、Wi-Fi、Windowsが待っている再起動、録画の形式を見ます。"],
    },
    {
      en: ["Warning signs", "What went wrong recently and may again: audio falling behind and frames dropped in the last stream, read from the OBS log, and on Windows, a restart without a clean shutdown. It also draws graphs of your network traffic and CPU, GPU and memory use."],
      ja: ["予兆", "最近起きて、また起きるかもしれないこと。OBSの記録（ログ）から読む音声の遅れと前回の配信で落ちたフレーム、Windowsのきれいに終了しなかった再起動です。PCの通信の量と、CPU、GPU、メモリの使用率のグラフも出します。"],
    },
    {
      en: ["Today's incidents", "A device disappeared, or OBS stopped while live, with a clue to which went first."],
      ja: ["今日の異常", "機材が見えなくなった、配信中にOBSが止まった。どちらが先に崩れたかの手がかりも出します。"],
    },
    {
      en: ["Changes since last time", "What changed since the state you saved, for example after the rehearsal the day before."],
      ja: ["前回との違い", "保存しておいた状態（前日のリハーサルのあとなど）から変わった点。"],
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
    { en: ["Read your stream key", "It never opens the OBS file that holds it."], ja: ["配信キーを読みません", "配信キーが入っているOBSのファイルは開きません。"] },
    { en: ["Open your devices", "It reads only what the system knows about them: names, drivers and saved settings. It opens no video or sound, so it never fights OBS for a device."], ja: ["機材を開きません", "読むのは、OSが持っている機材の名前、ドライバー、保存された設定だけです。映像も音も開かないので、OBSと機材を取り合いません。"] },
    { en: ["Show anything while you are live", "Only the tray icon changes, unless you choose to see problems."], ja: ["配信中は画面に何も出しません", "トレイのアイコンだけが変わります。設定で選んだときだけ、異常を出します。"] },
  ] as Record<Lang, [string, string]>[],
  useTitle: { en: "How to use it", ja: "使い方" },
  use: [
    { en: ["Install it and start it once", "It stays in the tray and starts with your PC (you can turn that off)."], ja: ["入れて、一度起動する", "トレイに常駐し、PCの起動と一緒に始まります（オフにできます）。"] },
    { en: ["Before the show, click the tray icon", "Read the checklist from the top. Amber is something to look at, red is a problem now."], ja: ["本番の前に、トレイのアイコンを押す", "点検表を上から見ます。アンバーは確認してほしい点、赤は今起きている問題です。"] },
    { en: ["After a rehearsal, save the state", "Press “Save this as the baseline”. Next time, it shows what changed since."], ja: ["リハーサルのあとに、状態を保存する", "「今の状態を基準として保存」を押します。次からは、そこから変わった点を出します。"] },
  ] as Record<Lang, [string, string]>[],
  installTitle: { en: "Install", ja: "入れ方" },
  install: {
    en: "The download opens the release page. Take the newest version at the top: the .exe for Windows, the .dmg for Mac. The Windows installer is not signed, so Windows shows a warning (SmartScreen) before it runs. The Mac app is checked by Apple (notarized) from version 0.8.1; for 0.8.0 and earlier, Apple explains how to open it.",
    ja: "ダウンロードのボタンはリリースのページを開きます。いちばん上の新しいバージョンから、Windowsは .exe、Macは .dmg を落とします。Windows用のインストーラーには署名が無いので、Windowsは実行の前に警告（SmartScreen）を出します。Mac用はバージョン 0.8.1 からAppleの確認（公証）を受けています。0.8.0 までの開き方はAppleが案内しています。",
  },
  appleHelp: { en: "Apple: open a Mac app from an unknown developer", ja: "Apple：開発元が不明なMacアプリを開く" },
  noLinux: { en: "There is no build for Linux.", ja: "Linux用はありません。" },
  source: { en: "Source code on GitHub", ja: "GitHubのソースコード" },
  notObs: {
    en: "Livecanary is a third-party tool. It is not made, endorsed or affiliated with the OBS Project. “OBS” and “OBS Studio” are names of the OBS Project's software.",
    ja: "Livecanary は第三者が作ったツールです。OBS Project が作ったものではなく、公認も提携もありません。「OBS」と「OBS Studio」は、OBS Project のソフトの名前です。",
  },
  license: { en: "MIT License", ja: "MITライセンス" },
  other: { en: "日本語", ja: "English" },
  // new: the words for the shared picture, for those who cannot see it
  shareAlt: {
    en: "Livecanary's checklist next to the page's title. The device names in it are made up.",
    ja: "Livecanary の点検表と、このページの題。点検表の機材名は架空のものです。",
  },
} as const;

export const say = (lang: Lang, word: W): string => word[lang];

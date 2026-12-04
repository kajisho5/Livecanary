// Wording for the mock-ups. Every version number, date and file size here is made up.

import type { Lang } from "../../types";

const words = {
  // The line under the top strip
  available: { en: "Version 0.6.0 is available", ja: "バージョン 0.6.0 があります" },
  youHave: { en: "You have 0.5.0", ja: "いまは 0.5.0 です" },
  seeUpdate: { en: "See update", ja: "内容を見る" },
  firstTitle: { en: "Livecanary can now look for new versions", ja: "新しいバージョンを確認できるようになりました" },
  firstSub: {
    en: "Once a day it asks GitHub Releases. Never while you are live. Nothing has been asked yet.",
    ja: "1日1回、GitHub Releases に問い合わせます。配信中は問い合わせません。まだ一度も問い合わせていません。",
  },
  firstOk: { en: "Allow", ja: "許可する" },
  firstOff: { en: "Turn off", ja: "オフにする" },

  // The update screen
  readyTitle: { en: "Version 0.6.0 is ready to install", ja: "0.6.0 に更新できます" },
  readyLead: { en: "You have 0.5.0. Released on 2026-12-10.", ja: "いまは 0.5.0 です。公開日は 2026-12-10 です。" },
  whatsNew: { en: "What is new", ja: "変わること" },
  new1: { en: "Finds two more Windows sound settings that can cut the sound.", ja: "音が止まる原因になるWindowsの音の設定を、あと2つ見つけます。" },
  new2: { en: "Reads devices with less load while you are live.", ja: "配信中に機材を読むときの負荷を下げました。" },
  whatHappens: { en: "What happens when you install", ja: "入れるときに起きること" },
  step1: {
    en: "Livecanary downloads the update from GitHub Releases and checks its signature.",
    ja: "GitHub Releases から更新を受け取り、署名を確かめます。",
  },
  step2: { en: "Livecanary closes, installs it, and opens again.", ja: "Livecanaryを閉じて入れ替え、もう一度開きます。" },
  step3: {
    en: "Version 0.5.0 is kept on this PC. If 0.6.0 fails to start twice, Livecanary goes back to 0.5.0.",
    ja: "0.5.0 はこのPCに残します。0.6.0 が2回続けて起動に失敗したら、0.5.0 に戻します。",
  },
  install: { en: "Install and restart", ja: "入れ替えて開き直す" },
  notes: { en: "Read the release notes on GitHub", ja: "リリースノートをGitHubで読む" },
  nothingSent: { en: "Nothing about this PC is sent", ja: "PCの情報は送りません" },
  neverAlone: { en: "Never installs by itself", ja: "勝手には入れ替えません" },
  downloading: { en: "Downloading 6.2 of 9.8 MB", ja: "受け取り中 6.2 / 9.8 MB" },
  cancel: { en: "Cancel", ja: "やめる" },

  // A major version
  majorTitle: { en: "Version 1.0.0 is out", ja: "バージョン 1.0.0 が出ています" },
  majorLead: {
    en: "This is a major version. Livecanary does not install a major version for you.",
    ja: "メジャーバージョンです。メジャーバージョンはLivecanaryからは入れ替えません。",
  },
  majorBody: {
    en: "A major version can change how things work. Read the release notes first. To move to it, download the installer from the release page yourself.",
    ja: "メジャーバージョンでは、動きが大きく変わることがあります。先にリリースノートを読んでください。入れるときは公開ページからインストーラーをご自身で受け取ります。",
  },
  openRelease: { en: "Open the release page", ja: "公開ページを開く" },
  staysOn: { en: "You stay on 0.5.0 until you install it", ja: "入れるまでは 0.5.0 のままです" },

  // Going back by hand
  backTitle: { en: "Go back to version 0.4.0", ja: "バージョン 0.4.0 に戻す" },
  backLead: { en: "You have 0.5.0. Version 0.4.0 is kept on this PC.", ja: "いまは 0.5.0 です。0.4.0 はこのPCに残してあります。" },
  whatHappensBack: { en: "What happens when you go back", ja: "戻すときに起きること" },
  backStep1: { en: "Livecanary closes, puts 0.4.0 back, and opens again.", ja: "Livecanaryを閉じて 0.4.0 に入れ替え、もう一度開きます。" },
  backStep2: {
    en: "Settings, baseline and timeline go back to the copies made just before 0.5.0 was installed.",
    ja: "設定、基準、記録は、0.5.0 を入れる直前の控えに戻ります。",
  },
  backStep3: { en: "Livecanary will not offer 0.5.0 again. Later versions are still offered.", ja: "0.5.0 はもう知らせません。それより後のバージョンは知らせます。" },
  backDo: { en: "Go back and restart", ja: "戻して開き直す" },
  noNetwork: { en: "Uses no network", ja: "通信は使いません" },

  // Stops about Livecanary itself
  rolledTitle: { en: "Version 0.6.0 did not start", ja: "バージョン 0.6.0 は起動できませんでした" },
  rolledText: {
    en: "Livecanary went back to 0.5.0. Settings, baseline and timeline are as they were before the update. Version 0.6.0 will not be offered again.",
    ja: "0.5.0 に戻しました。設定、基準、記録は、更新する前の状態です。0.6.0 はもう知らせません。",
  },
  seeRecord: { en: "See the record", ja: "記録を見る" },
  crashedTitle: { en: "Livecanary stopped unexpectedly", ja: "Livecanaryが予期せず止まりました" },
  crashedText: {
    en: "Yesterday at 21:14. A record was kept on this PC. Nothing was sent.",
    ja: "昨日の 21:14 です。記録をこのPCに残しました。どこにも送っていません。",
  },
  damagedTitle: { en: "The settings file was damaged", ja: "設定のファイルが壊れていました" },
  damagedText: {
    en: "Livecanary is using the copy saved on 12-03 21:40. The checks below are not affected.",
    ja: "12月3日 21:40 に保存した控えを使っています。下の点検には影響ありません。",
  },
  seeSelfCheck: { en: "See self-check", ja: "自己点検を見る" },

  // Settings
  updates: { en: "Updates", ja: "更新" },
  checkUpdates: { en: "Look for new versions", ja: "新しいバージョンを確認する" },
  checkUpdatesSub: {
    en: "Once a day, and never while you are live or recording. Livecanary asks GitHub Releases only. GitHub sees this PC's IP address, as it does for any download. Nothing about this PC is sent.",
    ja: "1日1回です。配信中と録画中は確認しません。問い合わせ先は GitHub Releases だけです。ふつうのダウンロードと同じく、このPCのIPアドレスがGitHubに伝わります。PCの情報は送りません。",
  },
  lastChecked: { en: "You have 0.5.0. Last looked today at 11:02. Nothing newer.", ja: "いまは 0.5.0 です。最後の確認は今日の 11:02 で、新しいバージョンはありませんでした。" },
  checkNow: { en: "Look now", ja: "いま確認する" },
  trouble: { en: "If something goes wrong", ja: "うまく動かないとき" },
  crashLink: { en: "Crash records (2)", ja: "落ちたときの記録（2件）" },
  selfLink: { en: "Self-check", ja: "自己点検" },
  backLink: { en: "Go back to version 0.4.0", ja: "バージョン 0.4.0 に戻す" },

  // Crash records
  crashTitle: { en: "Crash records", ja: "落ちたときの記録" },
  crashLead: {
    en: "When Livecanary stops unexpectedly, it writes down what it was doing. The records stay on this PC.",
    ja: "Livecanaryが予期せず止まると、そのとき何をしていたかを書き残します。記録はこのPCに残ります。",
  },
  crash1: { en: "Stopped while reading devices", ja: "機材を読んでいる途中で止まりました" },
  crash2: { en: "The window could not open", ja: "窓を開けませんでした" },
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
  neverSent: { en: "Never sent anywhere", ja: "どこにも送りません" },
  kept30: { en: "Kept for 30 days", ja: "30日間残します" },

  // Self-check
  selfTitle: { en: "Self-check", ja: "自己点検" },
  selfLead: { en: "Done when Livecanary started, at 12:00.", ja: "Livecanaryの起動時（12:00）に行いました。" },
  fonts: { en: "Built-in fonts", ja: "同梱の書体" },
  fontsSub: { en: "All 6 loaded", ja: "6つすべて読み込めました" },
  rulesPart: { en: "Rules", ja: "ルール" },
  rulesSub: { en: "6 of 6 loaded", ja: "6件すべて読み込めました" },
  settingsFile: { en: "Settings file", ja: "設定のファイル" },
  settingsFileSub: {
    en: "Damaged. Livecanary is using the copy saved on 12-03 21:40. The damaged file is kept as settings.json.damaged.",
    ja: "壊れていました。12月3日 21:40 に保存した控えを使っています。壊れたファイルは settings.json.damaged として残してあります。",
  },
  baselineFile: { en: "Baseline", ja: "基準" },
  timelineFile: { en: "Timeline", ja: "記録" },
  readable: { en: "Read without a problem", ja: "問題なく読めました" },
  dataFolder: { en: "Data folder", ja: "データのフォルダー" },
  writable: { en: "Can be written", ja: "書き込めます" },
  updateCheck: { en: "Update check", ja: "更新の確認" },
  updateCheckSub: {
    en: "Not running. While Livecanary is using a copy of the settings, it does not connect until you have reviewed them.",
    ja: "止めています。設定の控えを使っている間は、設定を確かめてもらうまで通信しません。",
  },
  confirmSettings: { en: "Review settings", ja: "設定を確かめる" },
  // Plan B (2026-12-04): Livecanary only says that a new version is out. It does not download or
  // install anything, so it needs no signing key.
  bAvailable: { en: "Version 0.8.0 is out", ja: "バージョン 0.8.0 があります" },
  bYouHave: { en: "You have 0.7.0", ja: "いまは 0.7.0 です" },
  bFirstSub: {
    en: "Once a day it asks GitHub whether there is a newer version. Never while you are live or recording. It downloads no update. Nothing has been asked yet.",
    ja: "1日1回、新しいバージョンがあるかをGitHubに問い合わせます。配信中と録画中は問い合わせません。更新のファイルは受け取りません。まだ一度も問い合わせていません。",
  },
  bTitle: { en: "Version 0.8.0 is out", ja: "バージョン 0.8.0 が出ています" },
  bLead: { en: "You have 0.7.0. Released on 2026-12-10.", ja: "いまは 0.7.0 です。公開日は 2026-12-10 です。" },
  bHow: { en: "How to install it", ja: "入れ方" },
  bStep1: {
    en: "Open the release page and download the installer for this PC:",
    ja: "公開ページを開いて、このPC用のインストーラーを受け取ります。",
  },
  bStep2: { en: "Quit Livecanary from its tray icon.", ja: "トレイのアイコンから Livecanary を終了します。" },
  bStep3: {
    en: "Open the installer. Your settings, baseline and timeline stay as they are.",
    ja: "インストーラーを開いて入れます。設定、基準、記録はそのまま残ります。",
  },
  bFile: { en: "Livecanary_0.8.0_x64-setup.exe", ja: "Livecanary_0.8.0_x64-setup.exe" },
  bNotes: {
    en: "What changed is in the release notes on that page (in English).",
    ja: "変わることは、公開ページのリリースノートに書いてあります（英語）。",
  },
  bMajorTitle: { en: "Version 1.0.0 is out", ja: "バージョン 1.0.0 が出ています" },
  bMajor: {
    en: "This is a major version. It can change how things work. Read the release notes before you install it.",
    ja: "メジャーバージョンです。動きが大きく変わることがあります。入れる前にリリースノートを読んでください。",
  },
  bNeverDownloads: { en: "Downloads no update", ja: "更新のファイルは受け取りません" },
  bCheckSub: {
    en: "Once a day, and never while you are live or recording. Livecanary asks GitHub only whether there is a newer version, and downloads no update. GitHub sees this PC's IP address, as it does for any web page. Nothing about this PC is sent.",
    ja: "1日1回です。配信中と録画中は確認しません。GitHubに新しいバージョンがあるかを聞くだけで、更新のファイルは受け取りません。ふつうのWebページと同じく、このPCのIPアドレスがGitHubに伝わります。PCの情報は送りません。",
  },
  bLastChecked: { en: "You have 0.7.0. Last looked today at 11:02. Nothing newer.", ja: "いまは 0.7.0 です。最後の確認は今日の 11:02 で、新しいバージョンはありませんでした。" },
} as const;

export type MockWord = keyof typeof words;
export const m = (lang: Lang, key: MockWord): string => words[key][lang];

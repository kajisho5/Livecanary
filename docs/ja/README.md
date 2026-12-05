<p align="center"><img src="../../assets/logo/app-icon-256.png" width="128" alt="Livecanary のアプリアイコン"></p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../../assets/logo/logo-on-dark.svg">
    <img src="../../assets/logo/logo-on-light.svg" height="48" alt="Livecanary">
  </picture>
</p>

<p align="center"><b>配信PCのための、読み取り専用の「カナリア」です。</b><br>
トレイに常駐して OBS Studio とPCを読み取り、トラブルになりやすい点を本番の前に知らせます。<br>
設定は変えません。PCの情報は送りません。配信キーも読みません。</p>

<p align="center">
  <a href="https://github.com/kajisho5/Livecanary/releases"><b>ダウンロード</b></a> ·
  <a href="https://kajisho5.github.io/Livecanary/ja/">紹介のページ</a> ·
  <a href="#何を見ているか">何を見ているか</a> ·
  <a href="#絶対にしないこと">絶対にしないこと</a> ·
  <a href="../../README.md">English</a>
</p>

<p align="center">
  <a href="https://github.com/kajisho5/Livecanary/releases"><img alt="最新のリリース" src="https://img.shields.io/github/v/release/kajisho5/Livecanary?include_prereleases&label=release"></a>
  <a href="https://github.com/kajisho5/Livecanary/actions/workflows/build.yml"><img alt="自動の検査" src="https://github.com/kajisho5/Livecanary/actions/workflows/build.yml/badge.svg"></a>
  <a href="../../LICENSE"><img alt="ライセンス：MIT" src="https://img.shields.io/github/license/kajisho5/Livecanary"></a>
</p>

![Livecanary の画面の3つの状態：見てほしい点が2つ、見てほしい点はありません、今、問題が起きています](../screens/overview-ja.png)

何も見つかっていないときは、画面に色を出しません。アンバーは本番の前に確認してほしい点、赤は今起きている問題を表します。画像の機材名は架空のものです。

> Livecanary は第三者が作ったツールです。OBS Project が作ったものではなく、公認も提携もありません。「OBS」と「OBS Studio」は、OBS Project のソフトの名前です。

## できること

Livecanary は最初に**下調べ**（probe）をします。OBSとPCの事実を集め、1つずつ「確認できた（どう確かめたか）」か「分からなかった」に分けます。推測では埋めません。必要な事実が読めなかったルールは働きません。そのとき画面には「読み取れませんでした」と出し、「問題なし」とは出しません。

画面は上から順に読む5行の点検表です。

1. **機材とドライバー。** OBSのバージョンと機材の組み合わせにある、既知の問題。まだ何も分かりません。相性のルールが無いため、この行はいつも「当てはまるルールがまだありません」と出します。ルールなしに「問題なし」とは出しません
2. **設定。** 本番に向かないPCやOBSの設定。見る点は下に並べています
3. **予兆。** じわじわ悪くなっているもの。いまはOBSのログから読む「音声の遅れ」だけです
4. **今日の異常。** 機材が見えなくなった、配信中にOBSが止まった。どちらが先に崩れたかの手がかりも出します
5. **前回との違い。** 保存した基準（前日のリハーサルなど）から変わった点。OBSのバージョン、プラグイン、録画の形式、出力モード、自動再接続の設定。機材とドライバー。OSのバージョン。USBの省電力。スリープまでの時間。機材ごとのオーディオ拡張機能と排他モード、「通信」の設定（Windows）

配信中は画面に何も出しません。トレイのアイコンだけが変わります（設定で、配信中も異常を画面に出すようにできます）。プラグインからの配信はOBSのログに残らないので、初めの設定では、OBSを開いているあいだも窓を自分からは出さず、新しいバージョンも確認しません（設定で切れます）。そのあいだに悪くなったことがあれば、OBSを閉じたときに一度だけ窓を出します。起きたことの記録はこのPCの中に30日間残ります。画面は日本語と英語です。

## 何を見ているか

ルールは1つずつ、[`rules/`](../../rules) の中のJSONファイルです。どのルールにも根拠のURLと、根拠を最後に読んだ日が書いてあります。バージョン 1.2.0 のルールは次のもので全部です（ファイルは13。うち3つがUSBの省電力の点検です）。

- **USBの省電力（セレクティブ サスペンド）が有効。** Windows。使っていない間に、WindowsがUSB機器を止めることがあります。キャプチャー機器・カメラ・オーディオ機器では、接続が切れる原因になることがあります。無効にする手順を見せます。根拠：[Microsoft](https://learn.microsoft.com/windows-hardware/drivers/usbcon/usb-selective-suspend)
- **同じ点検（電源オプションにこの設定が表示されないPC）。** Windows。設定はWindowsの電源のAPIで読むので、表示されていなくても読めます。手順には、Microsoftが案内している `powercfg` コマンドを使います。この設定そのものが無いPCでは、「この点検は当てはまりません」と出します。根拠：[Microsoft](https://learn.microsoft.com/troubleshoot/microsoftteams/teams-rooms-and-devices/usb-selective-suspend-status-unhealthy)
- **OBSが使う再生機材で、オーディオ拡張機能が有効。** Windows。オーディオ拡張機能は、機材によっては音のひずみや雑音の原因になることがあります。当てはまる機材の名前と、Microsoftの手順を見せます。オフにしても、音の問題が直るとは限りません。根拠：[Microsoft](https://support.microsoft.com/windows/fix-distorted-or-crackling-audio-in-windows-5304e452-38a6-4f3b-83cd-664beb3e68aa)
- **OBSが使っている最中でも、ほかのアプリが機材を独り占めできる。** Windows。機材が排他モードを許可し、さらに優先する設定です。Microsoftの説明では、あるアプリが独り占めしている間、その機材でのほかのアプリの音は止まります。OBSが使う機材（再生と録音の両方）の名前と、手順を見せます。根拠：[Microsoft](https://learn.microsoft.com/windows/win32/coreaudio/exclusive-mode-streams)
- **使われていない間に、ほかのアプリがOBSの機材を独り占めできる。** Windows。機材が排他モードを許可し、優先はしない設定です。ほかのアプリが先に独り占めすると、OBSがその機材を使えないことがあります。根拠：[Microsoft](https://learn.microsoft.com/windows/win32/coreaudio/exclusive-mode-streams)、[Microsoft](https://learn.microsoft.com/windows/win32/api/audioclient/nf-audioclient-iaudioclient-initialize)
- **通話などの間、Windowsがほかの音を小さくする。** Windows。サウンドのコントロール パネルの「通信」の設定です。通話などの通信をWindowsが検知すると、ほかの音を小さくするか、消します（既定は80%小さくする）。OBSが取り込んでいるPCの音も、小さくなったり消えたりすることがあります。根拠：[Microsoft](https://learn.microsoft.com/windows/win32/coreaudio/stream-attenuation)
- **録画がふつうのMP4で保存される。** WindowsとmacOS。録画の途中でOBSやPCが止まると、ふつうのMP4は開けなくなることがあります。根拠：[OBSのログ解析ツール](https://obsproject.com/analyzer)
- **OBSが管理者として動いていない。** Windows。情報として出すだけです。これだけで問題があるわけではありません。根拠：[OBSのログ解析ツール](https://obsproject.com/analyzer)
- **Wi-Fiでインターネットにつないでいる。** Windows。OBSのヘルプには、Wi-Fiは配信には不安定なことがあり、有線でつなぐことをすすめると書いてあります。Windowsが優先する既定のルートと、そのルートが通るアダプターの種類を見ます。根拠：[OBSのヘルプ](https://obsproject.com/kb/stream-connection-troubleshooting)、[Microsoft](https://learn.microsoft.com/windows-server/networking/technologies/network-subsystem/net-sub-interface-metric)
- **更新を終えるための再起動を、Windowsが待っている。** Windows。Microsoftによると、Windowsは更新を入れたあと、アクティブ時間の外で自動的に再起動しようとします。根拠：[Microsoft](https://learn.microsoft.com/windows/win32/api/wuapi/nf-wuapi-isysteminformation-get_rebootrequired)、[Microsoft](https://learn.microsoft.com/windows/deployment/update/waas-restart)
- **前回の配信で、OBSがフレームを落とした**（「予兆」に出します）。WindowsとmacOS。配信が終わったときにOBSがログに書く行から読みます。OBSのヘルプによると、フレームが落ちるのは、サーバーとの接続が安定していないか、ビットレートに追いつけていないときです。根拠：[OBSのヘルプ](https://obsproject.com/kb/stream-connection-troubleshooting)
- **この7日の間に、PCがきれいに終了しないまま再起動した**（「予兆」に出します）。Windows。システムのログのイベント41（Kernel-Power）から読みます。Microsoftによると、システムの応答が止まった、クラッシュした、または思いがけず電源が切れた場合に起きることがあります。根拠：[Microsoft](https://learn.microsoft.com/troubleshoot/windows-client/performance/event-id-41-restart)

OBSのヘルプのページには、まだ作っている途中だと書いてあります。

<p align="center"><img src="../screens/audio-ja.png" width="360" alt="Livecanary の画面。OBSが使う2つの機材でオーディオ拡張機能が有効なことと、USBの省電力が有効なことを出している"></p>

macOSでいま当てはまる設定のルールはMP4の1つだけです。異常、前回との違い、音声の遅れと落ちたフレームの予兆は、どちらのOSでも働きます。

**機材とドライバー。** 機材に当てはまるルールは、まだありません。この行には、OBSのログに名前がある機材と、Windowsが返したときはそのドライバーのバージョンを出します。

**排他モードと「通信」の設定は、Microsoftの説明に無い方法で読んでいます。** 設定が何をするかはMicrosoftの説明にありますが、Windowsがどこに保存するかは書かれていません。そこで、GitHubのWindowsのマシン（Windows Server 2022 と 2025、仮想の音の機材）で、サウンドのコントロール パネルから設定を1つずつ切り替え、Windowsが保存した場所を確かめました。Livecanary はその場所を読みます。一度も設定を変えていない機材や利用者には、値が保存されていません。そのときは、Microsoftが説明している既定（排他モードを許可して優先する、ほかの音を80%小さくする）と見なし、そのことを知らせの中に書きます。確かめたときに見なかった値が保存されていたら、「読み取れませんでした」と出します。Windowsの更新で保存の場所が変わることもありえますが、まだ見たことはありません。

**PCの数字のグラフ。** 「予兆」の下に直近10分の細い線を出します。PC全体で送っている量と受け取っている量、CPU・GPU・メモリの使用率です。「30分のグラフを見る」で数字ごとのグラフを開けます。5秒ごとに、OSが持っている数字を読みます。回線を測るための通信は流しません。数字はアプリのメモリーに30分だけ持ち、ファイルには書きません。上りと下りはPC全体で動いている量です。回線の上限ではありません。数字が高いか低いかの判断はしません。

- Windows：`GetIfTable2`（実際の機材のネットワークのうち、TCP/IPがつながっているもの）、`GetSystemTimes`、`GlobalMemoryStatusEx`、パフォーマンスカウンターの「GPU Engine」を読みます。GPUはタスクマネージャーと同じく、いちばん忙しいエンジンの値です（[MicrosoftのDirectXのブログ](https://devblogs.microsoft.com/directx/gpus-in-the-task-manager/)。カウンターそのものの説明のページは見つけられていません）。プロセッサーが64個より多いPCでは、Windowsが1つのプロセッサーグループの分しか返さないため、CPUは「分かりません」と出します
- macOS：`sysctl` の `NET_RT_IFLIST2`（EthernetとWi-Fiの64ビットの数）、`host_statistics`、`host_statistics64` を読みます。Appleはこれらをヘッダーとカーネルのソースでしか説明していません。メモリは、これらの数からLivecanaryが計算するので、「おおよそ」と書きます。GPUは、読み方の説明が見つからないので、いつも「分かりません」です
- 読めなかった数字は点線と「分かりません」で出します。0としては描きません
- GitHubのWindowsのマシン（仮想マシン）では、2つのネットワークの機材が同じダウンロードをどちらも全部数えていました。仮想マシンの機材と、その下にあるSR-IOVの機材です。Microsoftの説明では、SR-IOVの機材にはほかの仕組みがつながりません。そこで、TCP/IPがつながっている機材だけを数えます。Hyper-Vの仮想スイッチに機材を渡しているWindowsのPCでは、TCP/IPがつながる実際の機材が無いので、上りと下りは「分かりません」になります（試していません）

## 絶対にしないこと

- **設定を変えません。** OBSの設定もPCの設定も変えません。直し方を見せ、設定画面を開くところまでです。変えるのは利用者です。書き込むのは、自分のデータのフォルダの中の自分のファイル（設定、基準、記録、更新の確認の結果、`status.json`、はじめの4つの控え、落ちたときの記録）と、PCの起動時に自動で始めるための登録だけです。この登録は設定でオフにできます
- **PCの情報を送りません。** 通信は、許可したあとに1日1回、新しいバージョンがあるかをGitHubに聞くことだけです。配信中と録画中は聞きません。ふつうのWebページと同じく、IPアドレスはGitHubに伝わります。更新のファイルは受け取りません。新しいバージョンは公開ページから自分で入れます。書体はアプリの中に入っています。利用状況は送りません。確認は設定でオフにできます
- **配信キーを読みません。** 配信キーが入っているOBSのファイル（`service.json`）は開きません
- **機材を開きません。** キャプチャー機器と音声機器から読むのは、名前、ドライバーの情報、保存されている設定だけです。映像も音声も開かないので、OBSと機材を取り合いません
- **配信中は画面に何も出しません。** 設定で選んだときだけ、異常を出します

## 入れ方

[リリースのページ](https://github.com/kajisho5/Livecanary/releases)からインストーラーを落とします。いちばん上が最新のバージョンです。新しいバージョンはまず「プレリリース」として出し、3日後に「最新」にします。Livecanary が知らせるのは「最新」だけです。古いバージョンの上から入れても、Livecanary のフォルダーの中身（設定、基準、記録）はそのまま残ります（GitHubのWindowsとmacOSのマシンで、実際のインストーラーで確かめました）。

- Windows（64ビット）：`Livecanary_<バージョン>_x64-setup.exe`
- macOS（AppleシリコンとIntel）：`Livecanary_<バージョン>_universal.dmg`。バージョン 0.8.1 までのMac用はAppleシリコンだけのもので、名前は `Livecanary_<バージョン>_aarch64.dmg` です

**署名**

- Windows：インストーラーにコード署名が無いので、WindowsがSmartScreenの警告を出します
- macOS：バージョン 0.8.1 から、Developer ID で署名し、Appleの公証を受けています。GitHubのmacOSのマシンで、.dmg に「ブラウザーで落とした」印を付けてから、macOS自身の確認（`spctl`）にかけました。アプリは「公証済みの Developer ID」として受け入れられ、起動しました。実際のMacではまだ試していません。0.8.0 までは公証を受けていません。開き方はAppleが[開発元が不明なアプリを開く方法](https://support.apple.com/guide/mac-help/mh40616/mac)で案内しています

バージョン 0.9.0 から、Mac用のアプリは1つで、AppleシリコンのMacでもIntelのMacでも動きます（ユニバーサルバイナリ）。GitHubのAppleシリコンとIntelのmacOSのマシンで起動を確かめました。実際のMacではまだ試していません。

Linux用はありません。

## いまの状態

**バージョン 1.2.0 です。実際の配信PCでは、まだ試していません。** 頼りにする前に読んでください。

確かめたこと

- 中核（読み取り、ルール、違いの検出、異常の判断、結果のファイル）には自動テストがあります
- 変更のたびに、GitHubのWindowsとmacOSのマシンで、実際の下調べを動かしています。組み立てたアプリもそこで起動し、動くことと、自分のファイルを書くことを確かめています
- GitHubのWindowsのマシンで、USBの設定を実際の電源のAPIで読みました。`powercfg` でその設定を隠したあとも、読めました
- GitHubのWindowsのマシン（Windows Server 2022 と 2025）に仮想の音の機材（VB-CABLE）を入れ、サウンドのコントロール パネルで、排他モードの2つのチェックと「通信」の4つの選択肢を1つずつ切り替えました。どの切り替えでも、Windowsが保存する値が変わりました。最後に残した状態を、Livecanary の下調べが正しく読みました
- すべての画面を、サンプルのデータを使って、ブラウザーでアプリの窓の大きさで開きました。日本語と英語の両方です
- GitHubのWindowsとmacOSのマシンで、組み立てたアプリの設定のファイルをわざと壊して、起動し直しました。動き続けること、壊れたファイルを残すこと、結果を書くことを確かめました
- グラフの数字をGitHubのWindows（Server 2025）とmacOSのマシンで読みました。上り、下り、CPU、メモリは両方で読めました。GPUはWindowsで読めました。50MBのファイルを落とす間に、受け取った量はファイルの1.01倍（Windows）と1.05倍（macOS）増えました。1回読むのにかかった時間はWindowsで約1ミリ秒、macOSで約0.1ミリ秒でした

未確認のこと

- **実際の配信PC（OBS、キャプチャー機器、音の機材）。** まだ試していません
- **実際の音の機材から、音の設定を読むこと。** GitHubのWindowsのマシンでは、仮想の音の機材しか使っていません。オーディオ拡張機能は、まだどの機材からも読めたところを見ていません
- 家庭用の Windows 10・11 や、英語以外の表示のWindowsでの、排他モードと「通信」の設定
- 電源プランにUSBの設定が本当に無いPC（作りものの設定でしか試していません）
- 実際のWindowsやMacのデスクトップでの、窓とトレイのアイコン
- **組み立てたアプリを実際に落とすこと。** 落ちたときの記録を書く処理は中核のテストで確かめています（Windows・macOS・Linux）。アプリそのものを落としては確かめていません。書く間もなく止まったとき（強制終了、停電）は、記録が残りません
- 組み立てたアプリの窓が書体を読み込めたかを正しく知らせるか（ブラウザーでしか見ていません）
- かかる負荷。Livecanary は5秒ごとに見ます。機材の一覧は15秒ごと（配信中は30秒ごと）に読みます。一覧を読むのに、WindowsではPowerShellを、macOSでは `system_profiler` を使います

このバージョンに無いもの：機材とドライバーの相性のルール、OBSへのWebSocket接続（コマ落ちや回線の予兆に必要）、無音の検知、新しいバージョンを入れずに新しいルールを受け取ること、機材ごとの省電力の設定、基準の自動保存。

**「問題なし」は保証ではありません。** 「見てほしい点はありません」は、Livecanary が持っているルールでは、このPCに兆候が見つからなかったという意味です。本番が安全だという意味ではありません。バージョンごとの詳しい内容は [`docs/release-notes/`](../release-notes)（英語）にあります。

## Livecanary 自身に問題があるとき

一部がうまく動かなくても、点検を続けるように作っています。

- **自分のファイル。** 設定、基準、記録は別の名前で書いてから置き換えます。書きかけのファイルは残りません。置き換える前の中身は控え（`settings.json.good`）として残します。ファイルを読めなかったときは控えを使い、読めなかったファイルは消さずに残し（`settings.json.damaged`）、そのことを画面に出します。黙って初期の状態に戻すことはありません
- **自己点検。** 起動時に、同梱の書体とルールを読み込めたか、自分のファイルを読めたか、データのフォルダーに書き込めるかを確かめます。問題があった部分は点検の画面のいちばん上に出し、ほかの点検は続けます。「設定」→「自己点検」で見られます
- **落ちたときの記録。** Livecanary の一部が予期せず止まると、データのフォルダーの `crashes/` に記録を書きます。30日間残します。どこにも送りません。「設定」→「落ちたときの記録」で、記録を1つの文字のファイルにまとめて `exports` フォルダーに書き出せます。渡すかどうかは利用者が決めます。エラーの文には、フォルダーや機材の名前が入ることがあります
- 配信中と録画中は、これらを画面に出しません

## 結果のファイル

Livecanary はいまの結果を自分のデータのフォルダの `status.json` に書きます。同じPCのほかのソフトが読めます。書くのは、全体の段階（`clear`・`look`・`alert`・`unknown`）と、当てはまったルールです。`unknown` は、判断できなかったルールがあるという意味です。`clear` とは書きません。機材の情報、PCの名前、ユーザー名は書きません。どこにも送りません。形は [`docs/status-file.md`](../status-file.md)（英語）にあります。

## ルールの足し方

ルールは [`rules/`](../../rules) に置く1つのJSONファイルです。データだけで、何かを実行することはできません。

- 根拠のURL（`https://`）を1つ以上と、根拠を最後に読んだ日が必要です。無いルールは、テストが通しません
- 文言は、根拠が言っている範囲までです。「〜になる」ではなく「〜になることがある」と書きます
- 1年のあいだ誰も読み直していないルールには、「古い」という印が付きます

書き方は [`rules/README.md`](../../rules/README.md)（英語）にあります。

## 自分で組み立てる

Rust と Node.js 22 が必要です。アプリ本体を組み立てるには、[Tauriに必要なもの](https://tauri.app/start/prerequisites/)も入れます。

```
cargo test -p livecanary-core
cargo clippy -p livecanary-core --all-targets -- -D warnings
npm ci
npm run build
```

この4つは Linux、macOS、Windowsで動きます。アプリ本体はWindowsかmacOSで組み立てます。

```
npx tauri build
```

読み取り専用の下調べはコマンドとしても使えます。Livecanary に見えているものを、JSONで出します。

```
cargo run -p livecanary-core --bin livecanary-probe -- --pretty
```

`npm run dev` は、架空のサンプルのデータを使って、画面をブラウザーで開きます。デザインの作業に使います（`?scene=check`・`clear`・`alert`・`waiting`・`audio`。日本語にするには `&lang=ja` を足します）。

設計は [`docs/design.ja.md`](../design.ja.md) に、見た目の決まりは [`DESIGN.md`](../../DESIGN.md) にあります。

## 仲間のソフト

Livecanary は配信PCのための3つのソフトの1つです。3つは同じ見た目です。

| ソフト | 役目 | 状態 |
|---|---|---|
| **Livecanary** | PCとOBSを読み取って知らせる | バージョン 1.2.0 |
| [Livecarrier](https://github.com/kajisho5/Livecarrier) | 配信の送出だけをする | 設計の段階。まだ配っていません |
| [Livenest](https://github.com/kajisho5/Livenest) | 配信用のPCの設定を、項目ごとに確かめて整える | 設計の段階。まだ配っていません |

## ライセンス

[MIT](../../LICENSE)。Livecanary はAIのコーディング支援を使って書きました。

# Livecanary

配信PCに常駐し、OBS Studio とPCを読み取って、トラブルになりそうな点を先に知らせるソフト。

## 守ること

- **読み取り専用。** OBS・PCの設定、OBSのファイル、ドライバーには書き込まない。書くのは自分の記録・設定・基準・更新の確認の結果と、自動起動の登録だけ
- **推測で埋めない。** 事実は「確認できた（どう確かめたか）」か「分からなかった」。分からないものを「問題なし」と出さない
- **ルールには根拠URLと確認日が必須。** 文言は根拠が言っている範囲まで（「〜になることがある」）
- **配信キーに触れない。** `service.json` は開かない
- **機材を開かない。** 読むのは名前とドライバー情報だけ
- **配信中は画面に何も出さない**（設定で異常だけ出せる）
- **PCの情報は外へ送らない。** 通信は、新しいバージョンがあるかを GitHub に聞くことだけ（1日1回まで。利用者が許可したあと。配信中・録画中はしない。設定で切れる）。更新のファイルは受け取らない。利用状況も、落ちたときの記録も送らない
- 名前に「OBS」を入れない。OBS Project とは無関係だと明記する
- サンプル・テストデータは架空の名前（Delta Capture 4K、Nimbus Audio 8、Orbit Cam S）
- 文章では「版」を使わず「バージョン」と書く
- 日本語の文（画面の文言、ルールの文、説明書）を書いたり直したりしたら、yomiyasu（https://github.com/nanaism/yomiyasu ）の手順で見直す。意味・条件・言い切りの強さは変えない

## つくり

- `crates/core`：下調べ・ルール・違い・記録・報告。OSに依らずテストできる。判断はすべてここ
- `src-tauri`：トレイ常駐と窓。中核を呼んで見せるだけ
- `src`：窓の中身（React）。`src/dev` は設計確認用の見本で、製品には入らない
- `rules`：ルール（JSON）
- `docs/design.ja.md`：設計書
- `DESIGN.md`・`docs/design/screens/`：見た目の決まりと、承認済みの見本（3つのソフトで共通）。画面はこれに従う
- `assets/logo`：ロゴとアプリのアイコン

## 確かめ方

- `cargo test -p livecanary-core`、`cargo clippy -p livecanary-core --all-targets -- -D warnings`
- `npm run build`
- アプリ本体は Linux では組み立てられない。`cargo check -p livecanary --target x86_64-pc-windows-msvc` で検査し、実際の組み立てと実機の下調べは GitHub Actions（Windows・macOS）で行う
- 新しいものを足したら、プルリクエストを出す前に毎回バグの点検（`/code-review`）をする。見つかったものは直すか、直さない理由を設計書に書く
- 画面を変えたら `npm run dev` で開いて撮影して確認する（`?scene=check|clear|alert|waiting`、`?lang=ja`）

## リリース

`Cargo.toml` のバージョンと `package.json` のバージョンを揃えて上げ、`docs/release-notes/<バージョン>.md` を書く。main に入ると、そのバージョンの札（タグ）がまだ無いときだけ自動でリリースされる。メジャーバージョンは自動では上げない。

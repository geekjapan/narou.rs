# narou.rs — Development Status & Notes

本ファイルは `AGENTS.md` から分離した開発状況・既知課題。日常の作業ルールは `AGENTS.md` を参照。

## Edition 2024 注意事項

- `{}`フォーマット直後に文字列を書くとprefix扱いされるためスペースが必要
- 特に `regex::Regex::new(r"...").unwrap()` の直後に `.` で始まる式を書くとコンパイルエラーになる
- セミコロンで終わらせるか変数に代入すること

## フォークの開発状況（2026-12-23）

このフォークの `Cargo.toml` は v0.7.6。未リリースの変更は [変更履歴](../VERSION.md) に、コマンドごとの対応範囲は [COMMANDS.md](../COMMANDS.md) に記載する。

- [EPUB エンジンの選択](../README.md#epub-エンジンの選択) と [取得処理などの追加設定](../README.md#このフォークで追加の処理を有効にする) は、既定で上流の動作に合わせている。
- [FumiLoom 連携](fumiloom.md) は CLI・ネイティブ Web に対応。Linux x86_64 で v0.1.1 の実 CLI、Firefox での YAML・SQLite 操作、EPUBCheck 5.3.0 による検証を実施した。[自動テストの実行手順](../tests/README.md#fumiloom-連携の回帰テスト)も参照。
- 標準 XMP 付き JPEG で失敗した公開作品 2 作は、[FumiLoom #74](https://github.com/geekjapan/FumiLoom/issues/74) の修正後に画像を変更せず再検証済み。電子書籍リーダー実機での表示と端末送信は今回の対象外。

## 依存関係の脆弱性監査 (2026-12)
- `cargo audit --deny warnings` をルート `Cargo.lock` と `about-probe/Cargo.lock` に実行し、Platform portability の `audit` ジョブと Release の `audit` ジョブで必須化している。ローカルも同じ `.cargo/audit.toml` を使う。
- `.cargo/audit.toml` の `ignore` は修正版が存在しない unmaintained 情報勧告だけに使う。現時点は chrono / chrono-tz / chrono-tz-build (`RUSTSEC-2026-0543` / `0555` / `0559`) と serde_yaml 経由の unsafe-libyaml (`RUSTSEC-2024-0449`)。脆弱性・unsound・yank は拒否したままにし、移行が済んだ ignore は削除する。
- 組み込み Lite の依存は上流 AozoraEpub3_Lite の lockfile で管理する。上流の Platform / Release にも `cargo audit --deny warnings` を置き、2026-12-20 の v0.2.2 で zip 6.0 の脆弱性 7 件と yank された pin-project-lite を解消済み。
- sccache / WebDAV のフォールバックは通常のログ行にし、警告アノテーションを出さない。GitHub Actions は Node.js 24 対応のメジャー版 (checkout@v5 / upload-artifact@v6 / download-artifact@v7 / actions/cache@v5 など) を使う。
- `Swatinem/rust-cache@v2` は `save-if: false` の復元専用にする。多数ジョブが並列に保存すると GitHub Actions cache API のレート制限警告 (`You've hit a rate limit...`) が注釈に出るため。コンパイル結果の共有は sccache (WebDAV / GitHub Actions cache フォールバック) が担う。
- ライセンス表は `cargo-about` 0.9.3 で再生成したあと `python3 scripts/normalize-license-notices.py Third-Party-License.md Third-Party-License-non-GPL.md` で同一ライセンス名ブロックの順序と `Used by` 一覧を正規化する。cargo-about は同じライセンス名のブロック順が実行ごとに変わるため、正規化しないと license CI が偶発的に失敗する (2026-12-21)。

## 過去の互換性検証（2026-08、上流 v0.3.6 同期時点）

### 変換互換性
- **なろう**: narou.rb参照データと完全互換確認済み
- **カクヨム (ID=1177354055617350769)**: **完全互換達成** — 行数完全一致 (25,273/25,273)、行単位 diff 0件。`cargo test` の `tests/convert_parity.rs` で byte-for-byte fixture テスト通過
- ※米印変換、全角数字、ルビ、auto_join_line、各種文字変換も完全一致
- **ネイティブ EPUB3 生成 (2026-06)**: Java/AozoraEpub3 非依存の Rust ネイティブ経路 (`src/converter/epub/`) を実装。`epub`/`reader`/`ibooks` は既定で外部 AozoraEpub3 を優先。`convert.epub-engine=native` または `NAROU_RS_EPUB_ENGINE=native` でネイティブ生成。8作品で epubcheck 5.3.0 を 0 エラー/0 警告で通過。

### ダウンロード互換性
- なろう (n8858hb, 24セクション) DL完走確認済み
- カクヨム (ID=2, 294セクション) DL完走確認済み
- syosetu.org（ハーメルン）: UAランダム化、HTTP/1.1/Cookie/圧縮/curl fallback による403回避対応済み。R18 分離ドメイン h.syosetu.org も同一サイトとして対応
- Arcadia: `href` の `&amp;` デコード修正により本文取得修正済み

### Web UI
- 全APIエンドポイント実装済み (70+)
- Pure JS/CSS frontend (JP/EN切替、テーマ切替、レスポンシブ対応)
- WebSocket プッシュ通知 (ジョブ進捗、ログストリーミング)
- 自動更新スケジューラ (queue-backed, scheduler restart without server restart)
- キュー並列実行 (concurrency 有効時: primary lane DL/update + secondary lane convert/send)
- Basic認証、Host/Origin検証、CSRF対策、reverse proxy モード
- Windows タスクトレイ常駐 (`--hide-console`)

### コマンド実装状況 (詳細は `COMMANDS.md`)
- ✅ 完了 (21): init, list, tag, freeze, remove, setting, diff, send, mail, backup, clean, illust, help, version, log, folder, browser, alias, inspect, csv, trace
- 🟡 部分 (4): download, update, convert, web
- ❌ 未実装 (0): 全コマンド何らかの実装あり

## 未解決の既知課題

### 2026-04: WEB UI の自動更新ボタンが出ない件
- 現象: v0.1.32 で `latest_version != current_version` にも関わらず `update_available: false`
- 該当コード: `src/web/misc.rs::version_latest`
- 仮説: 不可視文字混入、キャッシュ不整合、v0.1.32 固有のコードバグ
- 再現環境は喪失 (ユーザー側アップデート済み、2026-04-26)
- `841bec5` で `NAROU_RS_RELEASE_BUILD` フラグ焼き込み済み
- 対応指針: `version_latest` 防御的書き直し、JS 側フォールバック判定、生バイト列検査

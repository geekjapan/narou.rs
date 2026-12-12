# 関連プロジェクト

## 上流とこのフォーク

[geekjapan/narou.rs](https://github.com/geekjapan/narou.rs) は [Rumia-Channel/narou.rs](https://github.com/Rumia-Channel/narou.rs) のフォークです。セルフアップデートは上流の配布版を参照します。このフォーク独自の機能を使う場合は [ビルド手順](../README.md#2-このフォークをビルドする)を参照してください。

## FumiLoom

[geekjapan/FumiLoom](https://github.com/geekjapan/FumiLoom) は EPUB 生成に利用できる外部 CLI です。利用者が別途導入し、`convert.epub-engine=fumiloom` で選択します。[連携ガイド](fumiloom.md) に設定方法と検証結果をまとめています。

- [narou.rs #13](https://github.com/geekjapan/narou.rs/issues/13) と [PR #14](https://github.com/geekjapan/narou.rs/pull/14) でエンジン選択と CLI 呼び出しを実装。
- [FumiLoom #72](https://github.com/geekjapan/FumiLoom/issues/72) に Web 小説の注記を使った共通の入力例を記載。
- [FumiLoom #74](https://github.com/geekjapan/FumiLoom/issues/74) の標準 XMP 付き JPEG への対応を [v0.1.1](https://github.com/geekjapan/FumiLoom/releases/tag/v0.1.1) で確認。

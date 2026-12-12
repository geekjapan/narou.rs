# FumiLoom で EPUB を作る

このフォークの CLI とネイティブ Web UI から、青空文庫形式の原稿を FumiLoom CLI に渡して EPUB を生成できます。対象端末は `epub`、`reader`、`ibooks` です。Kobo・MOBI は従来の自動選択を使います。Cloudflare Workers では利用できません。

## 導入

1. [このフォークをビルド](../README.md#2-このフォークをビルドする)し、`narou_rs` を使えるようにします。通常版・GPL 版のどちらでも利用できます。
2. [FumiLoom CLI v0.1.1](https://github.com/geekjapan/FumiLoom/releases/tag/v0.1.1) から OS と CPU に合う ZIP を取得して展開します。`fumiloom`（Windows は `fumiloom.exe`）のあるディレクトリを絶対パスで `PATH` に追加します。Linux・macOS では実行権限も確認してください。
3. 新しいターミナルで `fumiloom version` を実行し、`fumiloom 0.1.1` と表示されることを確認します。起動中の Web サーバーには再起動が必要です。
4. 小説を管理するフォルダへ移動します。新しい蔵書の場合だけ `narou_rs init` を実行します。AozoraEpub3 の場所は空欄でスキップできます。

## テキストで試す

次の 4 行を空行も含めて UTF-8 の `input.txt` として保存します。1 行目が書名、2 行目が著者、空行の後が本文です。

```text
星の便り
記録係

｜港《みなと》に船が着いた。
```

```sh
narou_rs setting device=epub convert.epub-engine=fumiloom
narou_rs setting convert.epub-engine
narou_rs convert input.txt --no-open -o book.txt
```

設定の読み取りで `fumiloom`、変換後に `book.epub を出力しました` と表示されます。`-o` には変換後のテキスト名を指定します。EPUB は同じ名前の拡張子を変えた `book.epub` です。書誌に「星の便り」「記録係」が入り、本文には「港」のルビ「みなと」が付きます。

登録済みの作品なら `narou_rs list` で ID を調べ、例えば ID が `1` なら `narou_rs convert 1 --no-open` を実行します。

## 設定の範囲と戻し方

- `device` は蔵書ごとの設定です。端末を変更すると関連設定も変わるため、既存の蔵書では `narou_rs setting device` で現在値を確認してください。
- `convert.epub-engine` も蔵書ごとに保存されます。対象の蔵書で `narou_rs setting convert.epub-engine=auto` を実行すると既定に戻せます。`auto` では外部 AozoraEpub3 を優先し、なければ組み込みの Lite を使います。どちらも利用できない場合はエラーになります。
- 一度だけ選びたい場合は、対応端末を設定した上で、bash などで `NAROU_RS_EPUB_ENGINE=fumiloom narou_rs convert 1 --no-open` と実行します。有効な環境変数が保存値より優先されます。
- [ネイティブ Web UI](../WEBUI.md#85-epub-エンジンの選択) では「オプション」→「環境設定」の「一般」で端末を確認し、「Global」で `convert.epub-engine` に「FumiLoom (epub / reader / ibooks)」を選んで保存します。作品一覧に戻り、対象を選択して「Convert」を実行します。

## 画像とエラーの確認

挿絵を有効にすると、変換先の作業ディレクトリ内にある参照画像だけを一時原稿と一緒に渡します。表紙は先頭画像として扱います。

| 確認項目 | FumiLoom v0.1.1 での扱い |
| --- | --- |
| 画像形式 | 静止 PNG、8 bit ベースライン JPEG。Exif、拡張 XMP、プログレッシブ JPEG は対象外 |
| ファイル数と容量 | 128 枚まで。各 8 MiB、合計 32 MiB まで。[寸法・画素数などの制約](https://github.com/geekjapan/FumiLoom/blob/v0.1.1/docs/RESOURCES.md)も適用 |
| 標準 XMP | 最初のフレームより前に 1 件まで。JPEG は元のバイト列のまま収録されるので、配布前に作者名や位置情報などを確認 |

- **CLI が見つからない**場合は、`narou_rs` を起動するユーザーの `PATH` を確認してください。相対パスのディレクトリは検索対象外です。
- **選択したエンジンで変換されない**場合は、対象端末と、Web サーバーを含む実行環境の `NAROU_RS_EPUB_ENGINE` を確認してください。
- **`resource-content`** が出た場合は、表示された画像の形式・メタデータ・容量を確認してください。v0.1.0 で標準 XMP 付き JPEG が拒否される場合は、v0.1.1 で再試行してください。

警告は `[WARNING] FumiLoom` と表示されます。CLI の起動、変換、EPUB の構造検査のいずれかが失敗すると、既存の EPUB を残して処理を終了します。他のエンジンでの再試行はありません。

## 検証記録

以下は Linux x86_64 での結果です。特記のないものは公式配布の FumiLoom CLI v0.1.1 を使いました。電子書籍リーダー実機は検証対象外です。

### 組版前の確認

[FumiLoom #72](https://github.com/geekjapan/FumiLoom/issues/72) と共通の入力例を使います。

各入力を UTF-8 で保存し、画像は原稿と同じディレクトリを基準に配置する。

```sh
fumiloom inspect sample.txt --from aozora --format json --resource-root .
fumiloom validate sample.txt --from aozora --strict --diagnostics-format json --resource-root .
```

| 入力 | inspect と validate の結果 |
| --- | --- |
| 短編 `｜星《ほし》が見えた。` | 「星」の読みは「ほし」。診断なし |
| #72 の連載例 | 大見出し「第一章」の下に中見出し「第一話」。区切り線、ページの左右中央、柱・前書き・後書きの開始と終了で `unknown-annotation` が計 8 件。strict の終了コードは 3 |
| `［＃挿絵（挿絵/1.png）入る］` と 1×1 の PNG | 画像 1 枚を認識。診断なし |

連載例に書名と著者を付け、narou.rs の一時原稿に整形すると、同じ目次階層のまま strict が終了コード 0 で完了する。区切り線は星印に変わり、柱と左右中央指定は消える。前書き、本文のルビ、後書きは残る。

v0.1.1 の [`--web-novel`](https://github.com/geekjapan/FumiLoom/blob/v0.1.1/docs/WEB_NOVEL.md) は明示指定で有効になる。FumiLoom 単体で連載例に表紙注記を追加してこのオプションを指定すると、表紙に `cover-image`、前後書きに `preface` と `afterword`、区切り線に `hr` が付いた。柱とページ中央の代替表示には警告が出る。narou.rs からの呼び出しではこのオプションを指定していない。

### 変換後の確認

上記の [テキスト変換例](#テキストで試す) を YAML と SQLite で実行し、書名・著者・ルビを確認した。各保存形式で同じユーザーの蔵書を 2 つ作り、一方でエンジンを `fumiloom` から `auto` に戻しても、他方の `native` が変わらないことを確認した。環境変数による一時的な切り替えでも保存値は変わらなかった。

```sh
cargo test --locked --test fumiloom -- --include-ignored
java -jar epubcheck.jar book.epub
```

リポジトリ直下で `cargo test` を実行する。テスト用の蔵書は終了時に削除される。EPUBCheck を手動で使う場合は [テキストで試す](#テキストで試す) で作った `book.epub` のあるフォルダで、`epubcheck.jar` を実際のパスに置き換えて実行する。

EPUBCheck 5.3.0 では次の 4 冊がそれぞれエラー 0 件、警告 0 件だった。ZIP 内の OPF、目次、本文も確認した。

| 入力と端末 | 確認結果 |
| --- | --- |
| 短編・epub | 書名「星の便り」と著者「記録係」が書誌に入り、本文に重複しない。「港」に「みなと」のルビ |
| 書誌なし・Web の reader | 冒頭の「最初の一行。」「次の一行。」を保持。書名は FumiLoom の既定値 Untitled |
| 表紙と挿絵・epub | 横書きで左開き。先頭画像と本文中の画像を計 2 枚収録 |
| 連載・Web の ibooks | 縦書きで右開き。「星の章」の下に「第一話」。前書き、ルビ、後書きとタグ probe を保持 |

### ネイティブ Web と CI

[FumiLoom E2E](https://github.com/geekjapan/narou.rs/actions/workflows/fumiloom.yml) は Linux x86_64 で FumiLoom と EPUBCheck の配布 ZIP の SHA-256 を照合し、実 CLI を使う統合テストと Firefox の操作テストを実行する。[ワークフロー](../.github/workflows/fumiloom.yml)ではテスト用の自作原稿と画像だけを使う。

ローカルでは Firefox、Java 21、Python の仮想環境を用意し、FumiLoom v0.1.1 を PATH に追加する。Firefox が自動検出されない場合は環境変数 `FIREFOX_BINARY` に実行ファイルの絶対パスを指定する。

```sh
python -m pip install selenium==4.52.0
cargo build --locked --bin narou_rs
python scripts/test-fumiloom-browser.py /path/to/epubcheck-5.3.0/epubcheck.jar
```

Firefox 162.0 で YAML・SQLite の両方について次を確認した。

1. 一覧から環境設定を開き、Global タブで FumiLoom を選択。保存して再読み込みしても選択が残る。
2. 作品を選択して Convert を実行。完了表示と EPUB の書名、タグ、目次、ルビを確認する。表紙に指定した[自作の 16 × 16 JPEG](../tests/fixtures/fumiloom/xmp.jpg) が標準 XMP を含む元のバイト列のまま 1 枚収録されていることも確認する。
3. テスト専用の CLI リンクを外して再実行。エラーが表示され、既存 EPUB のバイト列は変わらない。
4. EPUBCheck 5.3.0 で両方ともエラー・警告 0 件。

### 公開作品とビューアーの手動検証

2026-12-12 に「小説家になろう」から作品ごとに空の蔵書へ取得した。`download.interval=2`、`device=epub`、`convert.epub-engine=fumiloom`、`force.enable_illust=true` を指定し、`download -n` の後に取得した ID を `convert` に渡した。公開作品は CI の対象外で、本文、画像、生成物はリポジトリに含めていない。

| 入力 | v0.1.0 での初回結果 |
| --- | --- |
| 短編 N0056ND | 成功。narou.rs の調査ログに連続改行の警告 1 件 |
| 全 2 話の完結作 N9236NC | 成功。目次に両話を収録 |
| 挿絵付き短編 N8626F | 成功。画像 1 枚を収録 |
| 挿絵付き短編 N3375NC、N0031NC | いずれも FumiLoom が JPEG を `resource-content` で拒否。終了コード 3 |

v0.1.0 で失敗した 2 作は蔵書の複製で JPEG の XMP を除くと、どちらも画像 1 枚を収録できた。元ファイルとの差分が XMP の APP1 セグメントだけであることを確認した。

元のまま成功した 3 冊と再試験の 2 冊は EPUBCheck 5.3.0 でエラー・警告 0 件。Firefox と EPUB.js 0.3.93 でこの 5 冊と自作 3 冊を開き、本文の描画、縦横の書字方向、目次の移動先、該当する作品のルビ・画像の表示を確認した。電子書籍リーダー実機は検証対象外。

#### v0.1.1 での再検証

[FumiLoom #74](https://github.com/geekjapan/FumiLoom/issues/74) の修正を含む公式配布版で N3375NC と N0031NC を再取得・変換した。両作とも XMP を取り除かずに変換でき、EPUB 内の JPEG は取得した元画像とバイト単位で一致した。EPUBCheck 5.3.0 は 2 冊ともエラー・警告 0 件。Firefox と EPUB.js で両作の縦書き本文、挿絵、目次からの移動を確認した。

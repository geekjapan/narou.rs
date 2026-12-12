# FumiLoom 連携の確認

Linux x86_64 で FumiLoom CLI v0.1.0 を使用した。[FumiLoom #72](https://github.com/geekjapan/FumiLoom/issues/72) と共通の入力例について、narou.rs 側で期待する結果を以下に示す。

## 組版前の確認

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

## 変換後の確認

```sh
cargo test --locked --test fumiloom -- --include-ignored
java -jar epubcheck.jar book.epub
```

実バイナリを使うテストには PATH 上の fumiloom が必要。テスト用の蔵書は終了時に削除する。EPUBCheck で調べる場合は [変換手順](../COMMANDS.md) で生成した EPUB を指定する。

EPUBCheck 5.3.0 では次の 4 冊がそれぞれエラー 0 件、警告 0 件だった。ZIP 内の OPF、目次、本文も確認した。

| 入力と端末 | 確認結果 |
| --- | --- |
| 短編・epub | 書名「星の便り」と著者「記録係」が書誌に入り、本文に重複しない。「港」に「みなと」のルビ |
| 書誌なし・Web の reader | 冒頭の「最初の一行。」「次の一行。」を保持。書名は FumiLoom の既定値 Untitled |
| 表紙と挿絵・epub | 横書きで左開き。先頭画像と本文中の画像を計 2 枚収録 |
| 連載・Web の ibooks | 縦書きで右開き。「星の章」の下に「第一話」。前書き、ルビ、後書きとタグ probe を保持 |

## ネイティブ Web と CI

[FumiLoom E2E](../.github/workflows/fumiloom.yml) は Linux x86_64 で配布 ZIP の SHA-256 を照合し、実 CLI を使う統合テストと Firefox の操作テストを実行する。テスト用の自作原稿だけを使う。

ローカルでは Firefox、Java 21、Python の仮想環境を用意し、FumiLoom v0.1.0 を PATH に追加する。Firefox が自動検出されない場合は環境変数 `FIREFOX_BINARY` に実行ファイルの絶対パスを指定する。

```sh
python -m pip install selenium==4.52.0
cargo build --locked --bin narou_rs
python scripts/test-fumiloom-browser.py /path/to/epubcheck-5.3.0/epubcheck.jar
```

Firefox 162.0 で YAML・SQLite の両方について次を確認した。

1. 一覧から環境設定を開き、Global タブで FumiLoom を選択。保存して再読み込みしても選択が残る。
2. 作品を選択して Convert を実行。完了表示と EPUB の書名、タグ、目次、ルビを確認する。
3. テスト専用の CLI リンクを外して再実行。エラーが表示され、既存 EPUB のバイト列は変わらない。
4. EPUBCheck 5.3.0 で両方ともエラー・警告 0 件。

## 公開作品とビューアーの手動検証

2026-12-12 に「小説家になろう」から作品ごとに空の蔵書へ取得した。`download.interval=2`、`device=epub`、`convert.epub-engine=fumiloom`、`force.enable_illust=true` を指定し、`download -n` の後に取得した ID を `convert` に渡した。公開作品は CI の対象外で、本文、画像、生成物はリポジトリに含めていない。

| 入力 | 元のデータでの結果 |
| --- | --- |
| 短編 N0056ND | 成功。narou.rs の調査ログに連続改行の警告 1 件 |
| 全 2 話の完結作 N9236NC | 成功。目次に両話を収録 |
| 挿絵付き短編 N8626F | 成功。画像 1 枚を収録 |
| 挿絵付き短編 N3375NC、N0031NC | いずれも FumiLoom が JPEG を `resource-content` で拒否。終了コード 3 |

失敗した 2 作は蔵書の複製で JPEG の XMP を除くと、どちらも画像 1 枚を収録できた。元ファイルとの差分が XMP の APP1 セグメントだけであることを確認した。narou.rs は画像からメタデータを自動削除しない。

元のまま成功した 3 冊と再試験の 2 冊は EPUBCheck 5.3.0 でエラー・警告 0 件。Firefox と EPUB.js 0.3.93 でこの 5 冊と自作 3 冊を開き、本文の描画、縦横の書字方向、目次の移動先、該当する作品のルビ・画像の表示を確認した。電子書籍リーダー実機は検証対象外。

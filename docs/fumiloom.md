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

Web は設定の保存・再表示と変換子プロセスを検証した。ブラウザー操作は検証範囲に含めていない。

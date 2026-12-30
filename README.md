# gemini-write

> Gemini API で日本語の文章を生成する CLI

```sh
gemini-write [--model <MODEL>] [--level <LEVEL>] [--style <FILE> | --no-style] [--require <FILE>] [--timeout <SECONDS>] < 指示.txt > 出力.md
gemini-write guide
```

Claude Code から呼び出し、日本語の文章の生成を Gemini のモデルに任せるために作った Rust 製の CLI です。標準入力から指示を受け取り、生成された本文だけを標準出力へ出します。既定のモデルは `gemini-4-neon` で、`--model` で別のモデルに切り替えられます。

## インストール

mise の github バックエンドでインストールします。

```sh
mise use -g github:contour-gara/gemini-write
```

配布するバイナリは、Linux の x86_64 と aarch64、macOS の Apple Silicon と Intel、Windows の x86_64 の 5 種類です。

## 使い方

指示は標準入力から渡します。標準入力が空ならエラーになります。生成が終わると本文だけを標準出力へ出し、本文が改行で終わらなければ末尾に改行を 1 つ足します。

`--style` を省略すると、日本語の文章向けの内蔵の文体ルールをシステム指示として送ります。自分のルールを使うときは `--style`、ルールを送らないときは `--no-style` を指定します。内蔵の文体ルールでは、依頼文の素材が足りず本文が成り立たないときに、本文の後へ `=== 確認したい点 ===` の行と足りない情報の箇条書きが付くことがあります。

エラー、再試行のメッセージ、使用トークン数は標準エラー出力へ出します。終了コードは、成功で 0、失敗で 1、オプションの書き方の誤りで 2 です。生成が途中で切れるなどして、応答の `status` が `completed` 以外だった場合も失敗として扱い、本文は標準出力へ出しません。

Issue の ID や URL、コマンドのように一字も変えてはいけない語句が生成された本文に残っているかを確かめるときは、`--require` を使います。ファイルには 1 行に 1 つずつ語句を書きます。空行は無視されますが、行の前後の空白は取り除かず、行の内容をそのまま探します。欠けた語句が 1 つでもあれば、欠けた語句をすべて標準エラー出力に出し、終了コード 1 で終了します。このときも、本文は標準出力に出ます。ファイルを読めない場合と、語句が 1 つも書かれていない場合は、文章を生成する前に終了コード 1 で終了します。

リクエストには `store: false` を付けて送ります。これにより無くなるのは、あとから見返したり会話を続けたりするためのやり取りの保存です。[Google の規約](https://aistudio.google.com/docs/usage-policies)ではこれとは別に、禁止された使い方を検出するため、依頼文と出力を 55 日間保持するとしています。`store: false` を付けるとこの保持も無くなるという記載は、規約にはありません。

```sh
gemini-write --model gemini-4-hydrogen --level high --style style.md < 指示.txt > 出力.md
```

### オプション

| オプション | 説明 | 既定値 |
| --- | --- | --- |
| `--model <MODEL>` | 使うモデルの名前 | `gemini-4-neon` |
| `--level <LEVEL>` | 思考レベル。指定できる値はモデルごとに違い、CLI は検証せずに API へ送る | `low` |
| `--style <FILE>` | 文体ルールを書いたファイルのパス。内蔵の文体ルールの代わりに、中身だけをシステム指示として送る | 内蔵の文体ルール |
| `--no-style` | `--style` とは同時に指定できず、文体ルールを送らずに生成する | - |
| `--require <FILE>` | 本文に残っているかを確かめる語句を 1 行に 1 つずつ書いたファイルのパス。欠けた語句があれば終了コード 1 で終了する | なし |
| `--timeout <SECONDS>` | 1 回のリクエストのタイムアウト秒数。Retry-After で待つ秒数の上限も兼ねる | `180` |
| `--version` | バージョンの表示 | - |
| `--help` | 使い方の表示 | - |

### 再試行

HTTP ステータスが 429 か 5xx の場合は、最大 2 回まで再試行します。待ち時間は Retry-After ヘッダーの秒数で、ヘッダーが無ければ 1 回目は 2 秒、2 回目は 4 秒です。ただし、Retry-After ヘッダーの秒数が `--timeout` の秒数より長い場合は、待たずに終了コード 1 で終了します。それ以外のエラーは再試行しません。

## AI エージェントから使う

`gemini-write guide` を実行すると、AI エージェント向けの使い方の説明を標準出力に表示します。説明には、使う場面・依頼文に入れる項目・実行のしかた・出力の確かめ方・守ることを含みます。文章の生成はしないため、API キーが無くても表示できます。ほかのオプションとは同時に指定できず、指定すると終了コード 2 で終了します。

コマンドをインストールしただけでは、Claude Code が自分から gemini-write を使うとは限りません。そのため、使うきっかけになる記載を CLAUDE.md に置きます。使い方は CLAUDE.md に書かず、`gemini-write guide` に任せます。同じ説明を 2 か所に置くと内容がずれるためです。CLAUDE.md への記載例は次のとおりです。

```markdown
コミットメッセージ、PR、Issue、README など、人が読む日本語の文章を書く前に `gemini-write guide` を実行し、その説明に従う。
```

## 環境変数

| 環境変数 | 説明 | 必須 | 既定値 |
| --- | --- | --- | --- |
| `GEMINI_WRITE_GEMINI_API_KEY` | Gemini API のキー。未設定か空ならエラー | 必須 | なし |
| `GEMINI_WRITE_BASE_URL` | API のベース URL。テストでモックサーバーに向ける用途 | 任意 | `https://generativelanguage.googleapis.com` |

API キーの環境変数名を `GEMINI_WRITE_GEMINI_API_KEY` にしたのは、ほかのツールの環境変数との競合を避けるためです。

## 開発

### 開発環境

リポジトリを clone したあと、`mise install` を実行します。Rust を含む開発用のツールと、hk による Git のフックが入ります。

開発用のタスクは `mise tasks` で一覧できます。

### API キー

API キーは mise.local.toml の `[env]` に書きます。mise.local.toml は .gitignore に入っているため、コミットされません。

```toml
[env]
GEMINI_WRITE_GEMINI_API_KEY = "<API キー>"
```

### ツールの版を変えるとき

mise.lock に無い版は入れられない設定のため、mise.toml を書き換えて `mise install` したり、`mise use` を実行したりすると失敗します。

版を変えるときは、まず `mise lock <ツール名>@<版>` で mise.toml と mise.lock を更新します。次に `mise install` を実行し、mise.toml と mise.lock を一緒にコミットします。

### ワークフローを変えるとき

ワークフローの `uses:` を追加、変更、削除したら、`mise run actions-lock` を実行します。更新された `.github/workflows/actions.lock` もワークフローと一緒にコミットしてください。忘れるとコミット時のフックで失敗します。

### リリース

main ブランチで `mise run release` を実行します。引数には `patch`、`minor`、`major` のいずれかの段階か、版番号を渡します。省略時は `patch` です。

実行すると、最初に検査とテストを実行します。失敗すると、版上げも push もせずに止まります。通ると、版を上げたコミットとタグが push されます。タグの push を受けてワークフローが 5 種類のバイナリをビルドし、GitHub Releases に添付します。

## ライセンス

CC0 1.0 Universal です。LICENSE ファイルに記載しています。

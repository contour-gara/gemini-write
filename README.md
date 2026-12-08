# gemini-write

> Gemini API で日本語の文章を生成する CLI です。

```sh
gemini-write [--model <MODEL>] [--level <LEVEL>] [--style <FILE>] [--timeout <SECONDS>] < 指示.txt > 出力.md
```

gemini-write は、Claude Code から呼び出し、日本語の文章の生成を Gemini のモデルへ任せるために作った Rust 製の CLI です。指示を標準入力から受け取り、生成された本文だけを標準出力に出します。既定のモデルは `gemini-4-neon` で、`--model` で別のモデルに切り替えられます。

## インストール

mise の github バックエンドでインストールします。

```sh
mise use -g github:contour-gara/gemini-write
```

mise は GitHub Releases に添付したバイナリを取得します。配布するバイナリは Linux の x86_64 と aarch64、macOS の Apple Silicon と Intel、Windows の x86_64 の 5 種類です。Linux 向けは musl で静的リンクしています。

## 使い方

基本の書式は次のとおりです。

```sh
gemini-write [--model <MODEL>] [--level <LEVEL>] [--style <FILE>] [--timeout <SECONDS>] < 指示.txt > 出力.md
```

指示は標準入力から渡します。標準入力が空のときはエラーになります。生成が終わってから、本文だけをまとめて標準出力に出し、ストリーミングはしません。本文が改行で終わっていないときは、末尾に改行を 1 つ足します。

エラーや再試行のメッセージは標準エラー出力に出します。レスポンスに使用トークン数があれば、`使用トークン数: total_input_tokens=7 total_output_tokens=23` のような行を標準エラー出力に出します。終了コードは成功したら 0、失敗したら 1、オプションの書き方が間違っているときは 2 です。

文体ルールを渡す例です。

```sh
gemini-write --style style.md < 指示.txt > 出力.md
```

モデルと思考レベルを変える例です。

```sh
gemini-write --model gemini-4-hydrogen --level high < 指示.txt
```

### オプション

| オプション | 説明 | 既定値 |
| --- | --- | --- |
| `--model <MODEL>` | 使うモデルの名前を指定します。 | `gemini-4-neon` |
| `--level <LEVEL>` | 思考レベルを指定します。 | `low` |
| `--style <FILE>` | 文体ルールを書いたファイルのパスを指定します。 | なし |
| `--timeout <SECONDS>` | 1 回のリクエストのタイムアウトを秒で指定します。 | `600` |
| `--version` | バージョンを表示します。 | - |
| `--help` | 使い方を表示します。 | - |

`--level <LEVEL>` で指定できる値はモデルによって違うため、CLI は値を検証せずそのまま API に送ります。不正な値のときは API が返したエラーを表示します。

`--style <FILE>` は中身をシステム指示として送り、省略するとシステム指示を送りません。ファイルを読めないときはエラーになります。

### 再試行とエラー

HTTP ステータスが 429 か 5xx のときは、最大 2 回まで再試行します。待ち時間は、レスポンスに Retry-After ヘッダーがあればその秒数にします。なければ 1 回目は 2 秒、2 回目は 4 秒にします。再試行するたびに、何回目の再試行か、どの HTTP ステータスが返ったかを標準エラー出力に出します。

429 以外の 4xx、タイムアウト、通信エラーのときは再試行しません。HTTP ステータスが 2xx 以外で終わったときは、最後のステータスコードとレスポンス本文をそのまま標準エラー出力に出します。レスポンスから本文を取り出せないときは、レスポンス本文を標準エラー出力に出します。

## 環境変数

| 環境変数 | 説明 | 必須 | 既定値 |
| --- | --- | --- | --- |
| `GEMINI_WRITE_GEMINI_API_KEY` | Gemini API のキーです。設定されていないか空のときはエラーになります。 | 必須 | なし |
| `GEMINI_WRITE_BASE_URL` | API のベース URL です。テストでモックサーバーに向けるために使います。 | 任意 | `https://generativelanguage.googleapis.com` |

API キーの環境変数を GEMINI_API_KEY ではなく `GEMINI_WRITE_GEMINI_API_KEY` にしているのは、ほかのツールの環境変数と競合しないようにするためです。

## 仕組み

SDK は使わず、Gemini API の Interactions API を REST で直接呼びます。送り先は `POST {GEMINI_WRITE_BASE_URL}/v1beta/interactions` です。ヘッダーには `x-goog-api-key` と `Api-Revision: 2026-05-20` を付けます。リクエストボディには model、input、generation_config.thinking_level を入れます。`--style` を指定したときだけ system_instruction も入れます。本文は、レスポンスの steps 配列の最後のステップにあるテキストを取り出してつなげたものです。

## 開発

### 開発環境の作り方

開発に使うツールと環境変数は mise で管理し、ツールの版は mise.toml で固定しています。Rust も mise で入れます。mise.toml で Rust 1.100.1 を固定し、clippy と rustfmt、リリース用の 5 つのビルドターゲットも mise が入れます。rustup で直接ツールチェーンを入れたり切り替えたりしません。

開発環境を作る手順は次の 2 つです。

1. リポジトリを clone したら `mise install` でツールを入れます。
2. `hk install --mise` で Git のフックを入れます。

フックは hk で動き、コミットのたびに cargo fmt、cargo clippy、actionlint、zizmor、taplo、pkl のチェックを走らせます。ワークフローか `.github/workflows/actions.lock` をコミットに含むときは、`gh actions-lock --verify-local` も走ります。gh はグローバルに入れたものを使います。このフックで使うため、gh の拡張機能 gh-actions-lock を次のコマンドで入れておきます。

```sh
gh extension install github/gh-actions-lock
```

よく使うコマンドは mise のタスクにしてあります。

| タスク | 内容 |
| --- | --- |
| `mise run test` | cargo test を実行します。 |
| `mise run lint` | hk check --all を実行します。 |
| `mise run fix` | hk fix --all を実行します。 |
| `mise run actions-lock` | gh actions-lock を実行します。 |
| `mise run release` | リリースを実行します。 |

テストは本物の API を呼ばず、wiremock のモックサーバーを立てて CLI をサブプロセスとして実行して確かめます。

### API キーの設定

API キーは age で暗号化して mise.toml の `[env]` に置きます。mise の age 機能は実験的な機能なので、mise.toml の `[settings]` に `experimental = true` を入れてあります。mise はコマンドやタスクを実行する前に値を復号します。

設定手順は次のとおりです。

1. age の鍵を用意します。パスフレーズのない SSH 鍵 `~/.ssh/id_ed25519` があればそれを使えます。新しく作るときは `mise use -g age` のあと `mise exec -- age-keygen -o ~/.config/mise/age.txt` を実行します。
2. `mise set --age-encrypt --prompt GEMINI_WRITE_GEMINI_API_KEY` を実行して API キーを入力します。入力した値は画面に表示されず、暗号文が mise.toml に書き込まれます。

CI では復号の鍵がないため、ワークフローの env に `MISE_AGE_STRICT: "false"` を設定しています。これにより復号できない値を読み飛ばして残りの環境変数を読み込みます。

### ワークフローを変えたとき

GitHub Actions のワークフローで使うアクションは、gh actions-lock で `.github/workflows/actions.lock` に固定しています。ワークフローを作ったときや、uses: を追加・変更・削除したときは、`mise run actions-lock` を実行します。更新した `.github/workflows/actions.lock` はワークフローと一緒にコミットします。`.github/workflows/actions.lock` は手で編集しません。

コミット時には pre-commit フックが `gh actions-lock --verify-local` を実行し、`.github/workflows/actions.lock` の記録漏れを確かめます。記録漏れがあるとコミットが失敗するため、`mise run actions-lock` を実行し、更新された `.github/workflows/actions.lock` をコミットに含めて直します。上流でタグが別のコミットに付け替えられたことや、記録したコミットがもう存在しないことはこのチェックでは分からず、CI の actions-lock ジョブが確かめます。なお、このチェックは `mise run lint` では走りません。

CI は main への push で動き、hk check --all と cargo test を実行します。あわせて `.github/workflows/actions.lock` が最新かどうかを確かめます。

### リリースの手順

main ブランチで `mise run release` を実行します。引数で版上げの段階か版番号を渡せ、省略すると patch になります。

```sh
mise run release minor
```

`mise run release` は cargo-release を実行し、Cargo.toml の version を上げてコミットします。続いて `v0.1.1` のようなタグを打ち、main とタグを push します。

タグの push を受けて、リリース用のワークフローが動きます。ワークフローはまずタグのバージョンと Cargo.toml の version が一致するかを確かめ、違えば失敗します。一致すれば 5 種類のバイナリをビルドしてアーカイブにし、GitHub Releases に添付します。アーカイブの一番上に実行ファイルがあり、README.md と LICENSE も入っています。全アーカイブの SHA-256 を書いた SHA256SUMS も同じリリースに添付し、各アーカイブにビルドの来歴証明を付けます。

## ライセンス

CC0 1.0 Universal です。LICENSE ファイルにあります。

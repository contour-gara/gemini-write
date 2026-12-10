# gemini-write

> Gemini API で日本語の文章を生成する CLI

```sh
gemini-write [--model <MODEL>] [--level <LEVEL>] [--style <FILE>] [--timeout <SECONDS>] < 指示.txt > 出力.md
```

Claude Code から呼び出し、日本語の文章の生成を Gemini のモデルに任せるために作った Rust 製の CLI です。標準入力から指示を受け取り、生成された本文だけを標準出力へ出します。既定のモデルは `gemini-4-neon` で、`--model` で別のモデルに切り替えられます。

## インストール

mise の github バックエンドでインストールします。

```sh
mise use -g github:contour-gara/gemini-write
```

mise は GitHub Releases に添付したバイナリを取得します。配布するバイナリは、Linux の x86_64 と aarch64、macOS の Apple Silicon と Intel、Windows の x86_64 の 5 種類です。Linux 向けは musl で静的リンクしています。

## 使い方

基本の書式は次のとおりです。

```sh
gemini-write [--model <MODEL>] [--level <LEVEL>] [--style <FILE>] [--timeout <SECONDS>] < 指示.txt > 出力.md
```

指示は標準入力から渡します。標準入力が空ならエラーになります。生成が完了すると、本文だけをまとめて標準出力へ出します。ストリーミングは行いません。本文が改行で終わらない場合は、末尾に改行を 1 つ追加します。

エラーと再試行のメッセージは標準エラー出力へ出します。レスポンスに使用トークン数がある場合は、`使用トークン数: total_input_tokens=7 total_output_tokens=23` のような行を標準エラー出力へ出します。終了コードは、成功で 0、失敗で 1、オプションの書き方の誤りで 2 です。

文体ルールを渡す例です。

```sh
gemini-write --style style.md < 指示.txt > 出力.md
```

モデルと思考レベルを変更する例です。

```sh
gemini-write --model gemini-4-hydrogen --level high < 指示.txt
```

### オプション

| オプション | 説明 | 既定値 |
| --- | --- | --- |
| `--model <MODEL>` | 使うモデルの名前 | `gemini-4-neon` |
| `--level <LEVEL>` | 思考レベル | `low` |
| `--style <FILE>` | 文体ルールを書いたファイルのパス | なし |
| `--timeout <SECONDS>` | 1 回のリクエストのタイムアウト秒数 | `600` |
| `--version` | バージョンの表示 | - |
| `--help` | 使い方の表示 | - |

`--level <LEVEL>` に指定できる値はモデルごとに異なります。そのため CLI は値を検証せず、そのまま API へ送ります。不正な値の場合は API が返したエラーを表示します。

`--style <FILE>` を指定すると、ファイルの中身をシステム指示として送信します。省略時はシステム指示を送りません。ファイルを読めない場合はエラーになります。

### 再試行とエラー

HTTP ステータスが 429 か 5xx の場合、最大 2 回まで再試行します。待ち時間は、レスポンスに Retry-After ヘッダーがあればその秒数です。なければ 1 回目は 2 秒、2 回目は 4 秒待ちます。再試行のたびに、何回目の再試行かと返った HTTP ステータスを標準エラー出力へ出します。

429 以外の 4xx、タイムアウト、通信エラーでは再試行しません。HTTP ステータスが 2xx 以外で終わった場合は、最後のステータスコードとレスポンス本文をそのまま標準エラー出力へ出します。レスポンスから本文を取り出せない場合は、レスポンス本文を標準エラー出力へ出します。

## 環境変数

| 環境変数 | 説明 | 必須 | 既定値 |
| --- | --- | --- | --- |
| `GEMINI_WRITE_GEMINI_API_KEY` | Gemini API のキー。未設定か空ならエラー | 必須 | なし |
| `GEMINI_WRITE_BASE_URL` | API のベース URL。テストでモックサーバーに向ける用途 | 任意 | `https://generativelanguage.googleapis.com` |

API キーの環境変数名を GEMINI_API_KEY でなく `GEMINI_WRITE_GEMINI_API_KEY` にしたのは、ほかのツールの環境変数との競合を避けるためです。

## 仕組み

SDK は使わず、Gemini API の Interactions API を REST で直接呼び出します。送り先は `POST {GEMINI_WRITE_BASE_URL}/v1beta/interactions` です。ヘッダーには `x-goog-api-key` と `Api-Revision: 2026-05-20` を付けます。

リクエストボディには model、input、generation_config.thinking_level を入れます。`--style` の指定時のみ system_instruction も入れます。本文は、レスポンスの steps 配列の最後のステップにあるテキストを取り出してつなげたものです。

## 開発

### 開発環境の作り方

開発用のツールと環境変数は mise で管理し、ツールの版は mise.toml で固定しています。Rust も mise で導入し、mise.toml で Rust 1.100.1 を固定しています。clippy と rustfmt、リリース用の 5 つのビルドターゲットも mise が導入します。rustup でのツールチェーンの直接の導入や切り替えはしません。

リポジトリを clone したあと、`mise install` を実行すると開発環境が整います。ツールが導入されたあと、mise.toml の `[hooks]` にある `postinstall` によって `hk install --mise` が自動で実行され、Git のフックも入ります。`postinstall` は導入するツールが無いときも動くため、ツールを導入済みの人も `mise install` を実行すればフックが入ります。

環境変数 `CI` があるときは `hk install --mise` を実行しません。CI ではフックが要らないためです。GitHub Actions は `CI` を自動で設定します。

フックは hk で動作します。コミットのたびに cargo fmt、cargo clippy、actionlint、zizmor、taplo、pkl をチェックします。あわせて `mise lock --check` で mise.lock も確認します。ワークフローか `.github/workflows/actions.lock` をコミットに含む場合は、`gh actions-lock --verify-local` も実行します。

gh はグローバルに入れたものを使います。フックで使う gh の拡張機能 gh-actions-lock を、次のコマンドで導入しておきます。

```sh
gh extension install github/gh-actions-lock
```

よく使うコマンドは mise のタスクに登録済みです。

| タスク | 内容 |
| --- | --- |
| `mise run test` | cargo test の実行 |
| `mise run lint` | hk check --all の実行 |
| `mise run fix` | hk fix --all の実行 |
| `mise run actions-lock` | gh actions-lock の実行 |
| `mise run release` | リリースの実行 |

テストでは本物の API を呼びません。wiremock のモックサーバーを立て、CLI をサブプロセスとして実行して確認します。

### API キーの設定

API キーは age で暗号化し、mise.toml の `[env]` に置きます。mise の age 機能は実験的な機能のため、mise.toml の `[settings]` に `experimental = true` を書いています。mise はコマンドやタスクの実行前に値を復号します。

設定手順は次の 2 つです。

1. age の鍵を用意します。パスフレーズのない SSH 鍵 `~/.ssh/id_ed25519` があればそれを使えます。新しく作る場合は `mise use -g age` のあと `mise exec -- age-keygen -o ~/.config/mise/age.txt` を実行します。
2. `mise set --age-encrypt --prompt GEMINI_WRITE_GEMINI_API_KEY` を実行し、API キーを入力します。入力した値は画面に表示されず、暗号文が mise.toml に書き込まれます。

CI には復号の鍵がありません。そのためワークフローの env に `MISE_AGE_STRICT: "false"` を設定しています。これにより、復号できない値を読み飛ばし、残りの環境変数を読み込みます。

### ツールの版を変えたとき

ツールの版を変えるときは、mise.toml と mise.lock を一緒に更新してコミットします。mise.toml を書き換えてから `mise install` を実行したり、`mise use` を実行したりすると失敗します。次の手順で更新してください。

1. `mise lock taplo@0.10.0` のように `mise lock <ツール名>@<版>` を実行し、mise.toml の版と mise.lock を更新します。
2. `mise install` を実行してツールを導入します。
3. mise.toml と mise.lock を一緒にコミットします。

mise.lock だけを作り直すときは `mise lock` を実行します。mise.lock は手で編集しないでください。

リポジトリ直下の mise.lock は `mise lock` で生成します。mise.toml に記載した各ツールの版、ダウンロード URL、チェックサムを記録します。対象プラットフォームは linux-x64、linux-arm64、macos-arm64、windows-x64 です。hk と pkl が macos-x64 向けのバイナリを配布していないため、macos-x64 は対象外です。Rust は rustup で導入するため、mise.lock には版だけを記録し、URL とチェックサムは記録しません。

mise.toml と mise.lock の整合性は、hk のステップ `mise_lock` が `mise lock --check` で確認します。この確認はネットワークに接続せずに動作し、内容が食い違うと失敗します。pre-commit フック、`mise run lint`、CI の hk check --all で実行されます。確認に失敗したときは、`mise lock` か `mise run fix` を実行し、更新された mise.lock をコミットに含めてください。

mise.toml には `[tool_config]` の `locked = true` を設定しています。これにより、mise.toml に書いたツールは mise.lock に記録した版と URL からだけ導入され、記録の無い版は導入で失敗します。この設定は手元、CI、リリース用のワークフローのすべてで効きます。対象は mise.toml に書いたツールだけで、グローバルの mise の設定にあるツールには効きません。`[tool_config]` は mise 2026.8.6 以降で使えます。

### ワークフローを変えたとき

GitHub Actions のワークフローで使うアクションは、gh actions-lock で `.github/workflows/actions.lock` に固定しています。ワークフローの作成時や、uses: の追加・変更・削除時は `mise run actions-lock` を実行します。更新した `.github/workflows/actions.lock` はワークフローと一緒にコミットします。`.github/workflows/actions.lock` は手で編集しません。

コミット時は、pre-commit フックが `gh actions-lock --verify-local` を実行し、`.github/workflows/actions.lock` の記録漏れを確認します。記録漏れがあるとコミットが失敗します。その場合は `mise run actions-lock` を実行し、更新された `.github/workflows/actions.lock` をコミットに含めます。

このチェックでは、上流でのタグの別コミットへの付け替えや、記録したコミットの消失は分かりません。これらは CI の actions-lock ジョブが確認します。また、このチェックは `mise run lint` では実行されません。

CI は main への push で動作します。ツールの導入は mise.toml の `[tool_config]` の設定によって、CI でも mise.lock に記録した URL とチェックサムに従います。hk check --all と cargo test を実行し、あわせて `.github/workflows/actions.lock` が最新かを確認します。

### リリースの手順

main ブランチで `mise run release` を実行します。引数には版上げの段階か版番号を渡します。省略時は patch です。

```sh
mise run release minor
```

`mise run release` は cargo-release を実行し、Cargo.toml の version を上げてコミットします。続いて `v0.1.1` のようなタグを作成し、main とタグを push します。

タグの push を受けてリリース用のワークフローが動作します。ワークフローは最初にタグのバージョンと Cargo.toml の version の一致を確認し、不一致なら失敗します。一致した場合は 5 種類のバイナリをビルドしてアーカイブにし、GitHub Releases に添付します。アーカイブの一番上には実行ファイルを置き、README.md と LICENSE も同梱します。全アーカイブの SHA-256 を書いた SHA256SUMS も同じリリースに添付します。各アーカイブにはビルドの来歴証明が付きます。

## ライセンス

CC0 1.0 Universal です。LICENSE ファイルに記載しています。

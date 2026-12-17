<p align="center">
  <img src="assets/banner.svg" alt="harness-doctor — AI開発向けリポジトリの静的診断CLI" width="100%">
</p>

<p align="center">
  <b>AIに開発を任せる前に、リポジトリのハーネスを静的に診断する。</b>
</p>

<p align="center">
  <a href="https://github.com/karamage/harness-doctor/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/karamage/harness-doctor/actions/workflows/ci.yml/badge.svg"></a>
  <a href="Cargo.toml"><img alt="Rust 1.75+" src="https://img.shields.io/badge/rust-1.75%2B-orange"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue"></a>
  <a href="docs/rules.md"><img alt="7領域・30ルール" src="https://img.shields.io/badge/rules-30%20across%207%20areas-38bdf8"></a>
  <a href="#個人情報とファイルの扱い"><img alt="読み取り専用・通信なし" src="https://img.shields.io/badge/mode-read--only%20%C2%B7%20zero%20network-10b981"></a>
  <a href="README.md"><img alt="English" src="https://img.shields.io/badge/README-English-blue"></a>
</p>

<p align="center">
  <a href="https://karamage.github.io/harness-doctor/ja/">公式サイト・30ルール検索</a> ·
  <a href="#なぜ-harness-doctor-なのか">背景</a> ·
  <a href="#他のツールとの違い">比較</a> ·
  <a href="#導入">導入</a> ·
  <a href="#使い方">使い方</a> ·
  <a href="#診断する30ルール">30ルール</a> ·
  <a href="#ciでの使い方">GitHub Actions</a> ·
  <a href="#結果の読み方と終了コード">スコアと終了コード</a> ·
  <a href="#個人情報とファイルの扱い">セキュリティ</a> ·
  <a href="docs/rules.md">ルール詳細</a>
</p>

---

# Harness Doctor

AIコーディングエージェント（Claude Code、Codex、Cursorなど）に開発を任せる前に、リポジトリのどこを整えるべきかを静的に診断するRust製CLIツールです。

`AGENTS.md`・`CLAUDE.md`・`SKILL.md`、開発環境、検証可能な仕様、GitHub Actions CI、ガードレール（`.claude/settings.json`・`CODEOWNERS`）、反復の上限、CIの記録。この7領域を30ルールで読み取り、根拠となるファイルと行・フィールド位置、直し方、そして「まだ静的に確認できていないこと（`unknown`）」を返します。最初の5分で、どこから直すべきかと何が未確認かを判断できます。

<div align="center">
<img src="assets/demo-terminal.svg" alt="harness doctor が GitHub Actions の continue-on-error: true（VER-004）を検出する例" width="90%">
</div>

CIに`npm test`が書いてあっても、そのステップや親ジョブが`continue-on-error: true`で失敗を許容していれば、テスト呼び出しがある事実（`VER-003` pass）と失敗が無視される事実（`VER-004` critical fail）の両方を示します。テストが実際に通ったか、ブランチ保護が有効か、AIに自律権限を渡してよいかまでは推定しません。

---

## なぜ Harness Doctor なのか

AIコーディングエージェントにリポジトリを触らせる現場では、指示書やCI、ガードレールまわりの見落としがそのまま事故につながります。ハーネスエンジニアリングの土台として、次の4種類の欠陥を静的にあぶり出します。

- `AGENTS.md`や`CLAUDE.md`に書いた`@docs/architecture.md`が移動・削除されたまま残っている（`CTX-002`）
- CIのテストステップに`continue-on-error: true`が残り、壊れたPRが成功扱いになる（`VER-004`）
- `.claude/settings.json`が実在しないフックスクリプトを呼んでいる（`GRD-002`）、あるいは`permissions.allow`に`Bash(*)`のような広すぎる許可がある（`GRD-003`）
- `max_iterations`（`LOP-001`）や`escalation_target`（`LOP-003`）が未指定のまま自律ループを動かしている

### 他のツールとの違い

| 観点 | **harness-doctor** | Markdown専用の指示書リンター | LLMベースのスコアリングツール |
|---|:---:|:---:|:---:|
| 7領域すべてを横断診断（指示書・環境・仕様・CI・ガードレール・反復・観測） | **対応（30ルール）** | 指示書のみ | ツールによる |
| 完全オフライン・LLM呼び出しゼロ・テレメトリゼロ | **対応** | 概ね対応 | 非対応 |
| 読み取り専用（フック・ビルド・`git`を一切実行しない） | **対応** | 対応 | 実行を伴うことが多い |
| 読めない・判定不能な対象を`unknown`として理由つきで明示 | **対応** | 非対応 | 非対応 |
| 同じ入力でバイト単位に一致する決定的なJSON（`harness-doctor/v1`） | **対応** | 一部のみ | 非対応 |
| 本文・秘密情報・コマンド全文・絶対パスを出力しない | **対応** | ツールによる | 非対応 |

---

## 特徴

**読み取り専用で、何も実行しない。** 診断中にネットワーク通信、テレメトリ、LLM呼び出し、子プロセスの起動を一切行いません。Gitもビルドもフックも動かず、書き込みやキャッシュも作りません。設定ファイルは不要で、Git管理外のディレクトリでも動作します。

**分からないことを「ない」と言わない。** シンボリックリンクの先、1 MiBを超えるファイル、壊れたYAML、パイプを含む複雑なシェル行などで確認できなかった項目は、`unknown`として理由つきで返します。

**機械で比較しやすい決定的な出力。** ルールIDは以後の版で別の意味に再利用しません。JSONは同じ入力と引数なら同じバイト列になり、時刻も絶対パスも含みません。修正前後のJSONを突き合わせれば、どの指摘が消えたかをID単位で追えます。

**ファイルの中身を出力しない。** 出すのはルート相対パス、行番号、規定のフィールド位置だけです。ファイル本文、コマンド全文、環境変数の値、パーサーの生のエラーは出力しません。

---

## 導入

Rust 1.75以降が必要です（1.75 MSRVおよびstableで動作確認済み）。

### Cargoでインストール

```sh
cargo install --git https://github.com/karamage/harness-doctor --locked
harness --version
```

### ソースからビルド

```sh
git clone https://github.com/karamage/harness-doctor.git
cd harness-doctor
cargo build --release --locked
./target/release/harness --version
```

クローンしたディレクトリからPATHの通った場所へ入れる場合は`cargo install --path . --locked`を使います。依存クレートを一度取得すれば、ビルド・診断・テストはすべてオフラインで完結します。

---

## 使い方

```sh
# 現在のディレクトリを診断する
harness doctor

# 1領域だけを、passとnaも含めて詳しく見る
harness doctor ./my-app --only verification --verbose

# 同梱の30ルール満点見本を診断してみる
harness doctor examples/ready --verbose

# CI向け: warning以上のfailかunknownが1件でもあれば終了コード1
harness doctor . --format json --fail-on warning --require-complete > doctor.json

# criticalの指摘があっても終了コードは0のまま、レポートだけ残す
harness doctor . --fail-on never
```

| 引数 | 意味 |
|---|---|
| `PATH` | 診断するディレクトリ。省略時は現在のディレクトリ。親のGitルートは探さない |
| `--format human\|json` | 出力形式。既定は`human` |
| `--only <領域>` | `context` `environment` `specification` `verification` `guardrails` `loop` `observability`のどれか1つに絞る。選ばなかった領域は出力にも集計にも終了判定にも入らない |
| `--fail-on critical\|warning\|never` | 終了コード1にするfailの重要度。既定は`critical`。`warning`はcriticalも含む |
| `--require-complete` | 選択範囲に`unknown`が1件でもあれば終了コード1。`--fail-on never`より優先する |
| `--verbose` | human出力でpassとnaを含む全ルールと全根拠を表示する。JSONは常に全件なので変わらない |

human出力では、診断の範囲、重大な指摘と確認不能の件数、全体と領域ごとの点数、failとunknownの根拠と改善案、自律レベルの注記が上から順に並びます。根拠は通常3件まで表示し、残りは件数のみ示します。端末に出すときだけ色がつき、`NO_COLOR`を設定すると無効になります。

---

## 診断する30ルール

各ルールの判定条件、`na`と`unknown`になる条件、直し方は**[docs/rules.md](docs/rules.md)**（[English version](docs/rules.en.md)）にまとめています。

| 領域 | ルール | 主に見るもの |
|---|---|---|
| **context** | `CTX-001`〜`005` | `AGENTS.md`と`CLAUDE.md`の本文、`@docs/foo.md`形式の参照先、Skillsの`name`と`description`、指示書の二重管理 |
| **environment** | `ENV-001`〜`004` | ルートの`package.json`と`Cargo.toml`、ロックファイル、パッケージマネージャの一貫性、READMEのセットアップ手順 |
| **specification** | `SPC-001`〜`004` | 仕様ファイル、`- **ABC-001**`形式の要件ID、IDの重複、`Verify:`などによる検証への紐付け |
| **verification** | `VER-001`〜`005` | テストの入口、GitHub Actions、CIでのテスト呼び出し、`continue-on-error`、`pull_request`での起動 |
| **guardrails** | `GRD-001`〜`004` | `.claude/settings.json`の構文、フックが呼ぶスクリプトの存在、広すぎる`permissions.allow`、`CODEOWNERS` |
| **loop** | `LOP-001`〜`004` | `max_iterations`、`exit_condition`、`escalation_target`、`stuck_threshold` |
| **observability** | `OBS-001`〜`004` | `progress_file`、テスト結果のartifact保存、ジョブサマリー、テストステップの名前 |

`critical`は`CTX-002`（参照切れ）、`VER-004`（テスト失敗の黙殺）、`GRD-002`（存在しないフック）、`LOP-001`（反復上限なし）の4件です。どれも、放置するとAIが誤った前提で動くか、止まるべきところで止まらなくなる問題を選んでいます。

[examples/ready](examples/ready)は30ルールすべてを満たす最小のリポジトリで、各ファイルの書き方の見本として使えます。

---

## CIでの使い方

GitHub Actionsでは、JSONをartifactに残しつつ、`critical`の指摘でジョブを落とせます。

```yaml
name: harness-doctor
on: [pull_request]
permissions:
  contents: read
jobs:
  doctor:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - name: Install harness-doctor
        run: cargo install --git https://github.com/karamage/harness-doctor --locked
      - name: Diagnose
        run: harness doctor . --format json --fail-on critical > doctor.json
      - uses: actions/upload-artifact@v4
        if: always()
        with:
          name: harness-doctor
          path: doctor.json
```

JSONの利用側は`message`の文字列で分岐せず、`id`と`status`を使ってください。メッセージ文言は版によって改善することがあります。ツール自体の失敗（終了コード2）と診断で見つかった問題（終了コード1）は区別できます。

---

## 結果の読み方と終了コード

| status | 意味 |
|---|---|
| `pass` | 定義した静的条件を満たす |
| `fail` | 条件の不成立を確認した |
| `unknown` | 対象はあるが、確認に必要な情報が足りない。理由を必ず添える |
| `na` | その仕組みを使っていない、または対象範囲外 |

重要度は`critical`・`warning`・`info`の3段階で、ルールごとに固定しています。終了判定に使うのはfailの重要度だけで、unknownは`--require-complete`を付けたときだけ効きます。

```text
applicable = pass + fail + unknown
score      = floor(100 * pass / applicable)           # 静的チェック充足率
coverage   = floor(100 * (pass + fail) / applicable)  # 静的に判定できたルールの比率
```

`na`は分母に入れません。`applicable`が0のときはJSONで両方`null`、humanで「対象なし」と表示します。1つのルールで複数の違反が見つかっても1件として数えます。点数と閾値は製品の初期設定であり、実証済みの業界標準ではありません。高得点でも自律運転の許可・品質保証・認証を意味しないため、初版の自律レベルは常に`null`（未判定）です。

### 終了コード

上から順に、最初に当てはまった行を採用します。

| 条件 | 終了コード | 出力 |
|---|---:|---|
| `--help`や`--version`の正しい呼び出し | `0` | 標準出力に説明 |
| 引数エラー、ルートが存在しない・開けない・ディレクトリでない、診断全体を完了できない内部エラー | `2` | 標準出力は空。標準エラーに短い理由のみ |
| `--require-complete`でunknownがある | `1` | 完全なレポート |
| `--fail-on`の対象になるfailがある | `1` | 完全なレポート |
| それ以外 | `0` | 完全なレポート |

個々のファイルの構文エラーや読めないファイルは、終了コード2ではなく診断結果に含めます。スコアによる暗黙の終了条件はありません。

<details>
<summary><strong>JSONの形（スキーマ ID: <code>harness-doctor/v1</code>）</strong></summary>

キー名、型、列挙値、集計方法は固定で、フィールドの削除や意味の変更をするときはメジャー版を上げます。

```json
{
  "schema": "harness-doctor/v1",
  "version": "0.1.0",
  "mode": "static",
  "scope": ["loop"],
  "autonomy_level": null,
  "summary": { "pass": 2, "fail": 1, "unknown": 0, "na": 1, "critical_failures": 0, "score": 66, "coverage": 100 },
  "categories": { "loop": { "pass": 2, "fail": 1, "unknown": 0, "na": 1, "critical_failures": 0, "score": 66, "coverage": 100 } },
  "results": [
    {
      "id": "LOP-003", "category": "loop", "severity": "warning", "status": "fail",
      "title": "人への引き継ぎ先", "message": "人への引き継ぎ先が未記載です。",
      "evidence": [{ "path": ".harness/workflows/fix.md", "line": null, "field": "loop_frames[0].escalation_target" }],
      "remediation": "上限到達時に誰へ何を渡すかを記述してください。"
    }
  ]
}
```

`results`はstatus（`fail`、`unknown`、`pass`、`na`の順）、重要度、IDの順に並びます。`evidence`はパス、行、フィールドの昇順で、`null`は最後に来ます。`remediation`は`fail`と`unknown`で必ず文字列、`pass`と`na`では`null`になります。

</details>

<details>
<summary><strong>対応している技術（v0.1）</strong></summary>

| 対象 | 初版で読むもの |
|---|---|
| 指示書 | ルートの`AGENTS.md`、`CLAUDE.md` |
| Skills | `.claude/skills/*/SKILL.md`、`.agents/skills/*/SKILL.md` |
| 言語 | ルートの`package.json`（npm、pnpm、yarn、bun）と`Cargo.toml` |
| 仕様 | `spec.md`、`SPEC.md`、`specs/**/*.md`、`docs/specs/**/*.md` |
| CI | GitHub Actionsの`.github/workflows/*.yml`と`*.yaml` |
| ガードレール | `.claude/settings.json`、`CODEOWNERS`（`.github/`、ルート、`docs/`の順で最初の1件） |
| 反復処理 | CC Harness Studioの`.harness/workflows/*.md`の`loop_frames`、仕様のfront matterの`worker` |

CIではmacOSとLinux（`ubuntu-latest`）を対象にしています。

</details>

---

## 診断の限界

静的な読み取りで判断できる範囲には限りがあります。初版では以下を判断しません。

- テストが実際に通るか、テストに意味があるか、実行時間や費用
- 自然言語の意味の矛盾（`CTX-005`は`AGENTS.md`と`CLAUDE.md`が実質同一かどうかだけを見る）
- ブランチ保護、必須チェック、`CODEOWNERS`の承認強制、担当者の実在、AIに渡す実効権限
- Node.js・Rust以外のビルド、GitHub Actions以外のCI、モノレポのパッケージごとの評価、ユーザー全体の設定

シェルは解釈しません。CIの`run`は1行ずつ空白で区切った先頭のトークンだけを見ます。`npm ci && npm test`のようにパイプ、リダイレクト、`&&`、`;`、変数展開を含む行は判定対象外になり、判定に必要なら`unknown`になります。テストを確実に検出させたいなら、`run: npm test`のように単独の行で書いてください。認識するテスト呼び出しはnpm、pnpm、yarn、bunの`test`と`run test`、それに`cargo test`だけで、`echo npm test`や`npm test:unit`は一致しません。

フックの`"$CLAUDE_PROJECT_DIR"/.claude/hooks/x.sh`のような変数入りのパスも評価せず`unknown`にします。`./.claude/hooks/x.sh`と書けば存在を確認できます。

## 個人情報とファイルの扱い

- 診断はローカルで完結し、外部へは何も送りません。テレメトリもありません。
- 読む範囲は対応表のパスに限り、`.git`、`node_modules`、`target`、`dist`、`vendor`、`.next`、`.venv`は列挙しません。
- `.env`、`.env.*`、`*.pem`、`*.key`、`*.local.*`は、参照先として名前が出てきても本文を開きません。ロックファイル、`@`参照の参照先、フックが呼ぶスクリプトはルート内に通常ファイルとしてあるかどうかだけを確かめ、中身は読みません。
- シンボリックリンクはルート引数だけを実体に解決し、その配下ではファイルもディレクトリも追いません。ルートの外やホームディレクトリの設定、グローバルなGit設定には依存しません。
- 出力に含めるのはルート相対パス、行番号、規定のフィールド位置だけです。端末に表示するパスの制御文字と双方向テキスト制御文字はエスケープします。
- 1ファイル1 MiB、合計32 MiB、候補ファイル2,000件、深さ12階層を読み取りの上限にしています。超えた入力は理由つきの`unknown`になります。

セキュリティ上の報告手順は[SECURITY.md](SECURITY.md)を参照してください。

---

## ライブラリとして使う

コアはライブラリ`harness_doctor`として再利用できます。処理は「読み取り対象の列挙 → 解析済みの事実 → ルール評価 → 集計 → 表示」の順に進み、ルール評価の関数はファイルシステムに触れません。

```rust
use harness_doctor::{diagnose, exit_code, render, Category, FailOn, Options};

let options = Options { scope: vec![Category::Verification], ..Options::default() };
let report = diagnose("./my-app".as_ref(), &options)?;
for result in &report.results {
    println!("{} {:?}", result.id, result.status);
}
print!("{}", render::json(&report));
let code = exit_code(&report, FailOn::Critical, false);
```

## 開発とコントリビューション

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
./target/release/harness doctor tests/fixtures/loop-missing-escalation --only loop --format json
```

コード構成とルール追加の手順は[AGENTS.md](AGENTS.md)および[CONTRIBUTING.md](CONTRIBUTING.md)にまとめています。受け入れ試験とテストの対応表は[specs/acceptance.md](specs/acceptance.md)にあります。このリポジトリ自身もCIで`harness doctor`にかけています。

## ライセンス

[MIT](LICENSE)

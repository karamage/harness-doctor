# Harness Doctor

AI に開発を任せる前に、リポジトリのどこを整えればよいかを静的に診断する CLI。

指示書、開発環境、仕様、テストと CI、ガードレール、反復の上限、記録の残し方。この 7 領域を 30 のルールで読み取り、根拠のファイルと行、直し方、そして「まだ確認できていないこと」を返す。最初の 5 分で、どこから直すかと、何がまだ分からないかを判断できることを目指している。

```text
$ harness doctor ./my-app --only verification
Harness Doctor 0.1.0   静的診断 / verification
重大な指摘 1件（VER-004）   確認不能 0件
verification   充足率 80/100   判定率 100%   pass 4 / fail 1 / unknown 0 / na 0

■ 指摘 (fail) 1件

[critical] VER-004  テストのステップまたはその親ジョブが continue-on-error: true で、テストが失敗してもCIが成功扱いになります
  .github/workflows/check.yml:9  jobs.check.steps[0].continue-on-error
  改善案  根拠の continue-on-error: true を削除するか false にし、テストが失敗したらCIが失敗するようにしてください。不安定なテストは別のジョブに隔離して直してください。

充足率は静的チェックの充足率です。テストの成否、品質保証、自律運転の許可を意味しません。
自律レベル未判定。実行結果と人の承認範囲は未確認です。
```

CI に `npm test` が書いてあっても、そのステップが失敗を許容していれば、テストがあるという事実と失敗が無視されるという事実の両方を示す。テストが実際に動いたか、ブランチ保護が有効か、AI に権限を渡してよいかまでは推定しない。

## 特徴

読み取り専用で、何も実行しない。診断中にネットワーク通信、テレメトリ、LLM 呼び出し、子プロセスの起動を一切しないので、Git もビルドもフックも動かない。対象ディレクトリの内外に書き込みやキャッシュも作らない。設定ファイルは不要で、Git 管理外のディレクトリでも動く。

分からないことを「ない」と言わない。シンボリックリンクの先、1 MiB を超えるファイル、壊れた YAML、パイプを含むシェル行などで確認できなかった項目は `unknown` として理由つきで返す。黙って「存在しない」と判定することはない。

結果は機械で比較しやすい。ルール ID は以後の版で別の意味に再利用しない。JSON は同じ入力と引数なら同じバイト列になり、時刻も絶対パスも含まない。修正前後の JSON を突き合わせれば、どの指摘が消えたかを ID 単位で確認できる。

ファイルの中身を出力しない。出すのはルート相対のパス、行番号、規定のフィールド位置だけで、ファイル本文、コマンド全文、環境変数の値、パーサーの生のエラーは出さない。

## 導入

Rust 1.75 以降が必要（動作を確認したのは 1.82）。

```sh
git clone https://github.com/karamage/harness-doctor.git
cd harness-doctor
cargo build --release --locked
./target/release/harness --version
```

PATH の通った場所に置く場合は、クローンしたディレクトリで `cargo install --path . --locked` を使う。クローンせずに `cargo install --git https://github.com/karamage/harness-doctor --locked` でも入る。依存クレートを一度取得すれば、ビルド、診断、テストはネットワークなしで完結する。

## 使い方

```sh
# 現在のディレクトリを診断する
harness doctor

# 1 領域だけを、pass と na も含めて詳しく見る
harness doctor ./my-app --only verification --verbose

# CI 向け: warning 以上の fail か unknown が 1 件でもあれば終了コード 1
harness doctor . --format json --fail-on warning --require-complete > doctor.json

# critical の指摘があっても終了コードは 0 のまま、レポートだけ残す
harness doctor . --fail-on never
```

| 引数 | 意味 |
|---|---|
| `PATH` | 診断するディレクトリ。省略時は現在のディレクトリ。親の Git ルートは探さない |
| `--format human\|json` | 出力形式。既定は `human` |
| `--only <領域>` | `context` `environment` `specification` `verification` `guardrails` `loop` `observability` のどれか 1 つに絞る。選ばなかった領域は出力にも集計にも終了判定にも入らない |
| `--fail-on critical\|warning\|never` | 終了コード 1 にする fail の重要度。既定は `critical`。`warning` は critical も含む |
| `--require-complete` | 選択範囲に `unknown` が 1 件でもあれば終了コード 1。`--fail-on never` より優先する |
| `--verbose` | human 出力で pass と na を含む全ルールと全根拠を表示する。JSON は常に全件なので変わらない |

human 出力の上から順に、診断の範囲、重大な指摘と確認不能の件数、全体と領域ごとの点数、fail と unknown の根拠と改善案、自律レベルの注記が並ぶ。根拠は通常 3 件まで表示し、残りは件数だけ示す。端末に出すときだけ色がつき、`NO_COLOR` を設定すると無効になる。

## 診断する 30 ルール

各ルールの判定条件、`na` と `unknown` になる条件、直し方は [docs/rules.md](docs/rules.md) にまとめた。概要は次のとおり。

| 領域 | ルール | 主に見るもの |
|---|---|---|
| context | CTX-001〜005 | `AGENTS.md` と `CLAUDE.md` の本文、`@docs/foo.md` 形式の参照先、Skills の `name` と `description`、指示書の二重管理 |
| environment | ENV-001〜004 | ルートの `package.json` と `Cargo.toml`、ロックファイル、パッケージマネージャの一貫性、README のセットアップ手順 |
| specification | SPC-001〜004 | 仕様ファイル、`- **ABC-001**` 形式の要件 ID、ID の重複、`Verify:` などによる検証への紐付け |
| verification | VER-001〜005 | テストの入口、GitHub Actions、CI でのテスト呼び出し、`continue-on-error`、`pull_request` での起動 |
| guardrails | GRD-001〜004 | `.claude/settings.json` の構文、フックが呼ぶスクリプトの存在、広すぎる `permissions.allow`、CODEOWNERS |
| loop | LOP-001〜004 | `max_iterations`、`exit_condition`、`escalation_target`、`stuck_threshold` |
| observability | OBS-001〜004 | `progress_file`、テスト結果の artifact 保存、ジョブサマリー、テストステップの名前 |

critical は CTX-002（参照切れ）、VER-004（テスト失敗の黙殺）、GRD-002（存在しないフック）、LOP-001（反復上限なし）の 4 つ。どれも、放置すると AI が誤った前提で動くか、止まるべきところで止まらなくなる問題を選んだ。

[examples/ready](examples/ready) は 30 ルールすべてを満たす最小のリポジトリで、各ファイルの書き方の見本として使える。

## 結果の読み方

| status | 意味 |
|---|---|
| `pass` | 定義した静的条件を満たす |
| `fail` | 条件の不成立を確認した |
| `unknown` | 対象はあるが、確認に必要な情報が足りない。理由を必ず添える |
| `na` | その仕組みを使っていない、または対象範囲外 |

重要度は `critical`、`warning`、`info` の 3 段階で、ルールごとに固定している。終了判定に使うのは fail の重要度だけで、unknown は `--require-complete` を付けたときだけ効く。

### スコアの計算

領域ごとと選択範囲全体について、ルールの件数で計算する。重み付けも領域の平均もしない。1 つのルールで複数の違反が見つかっても 1 件として数える。

```text
applicable = pass + fail + unknown
score      = floor(100 * pass / applicable)      # 静的チェック充足率
coverage   = floor(100 * (pass + fail) / applicable)  # 静的に判定できたルールの比率
```

`na` は分母に入れない。`applicable` が 0 のときは JSON で両方 `null`、human で「対象なし」と表示する。たとえば pass 6、fail 2、unknown 2、na 3 なら score 60、coverage 80 になる。coverage はテストカバレッジとは別物だ。

点数と閾値は製品の初期設定で、実証済みの業界標準ではない。高得点でも自律運転の許可、品質保証、認証を意味しないので、初版の自律レベルは常に `null`（未判定）にしている。スコープや版が違う結果どうしは単純に比較しないでほしい。

## 終了コード

上から順に、最初に当てはまった行を採用する。

| 条件 | 終了コード | 出力 |
|---|---:|---|
| `--help` や `--version` の正しい呼び出し | 0 | 標準出力に説明 |
| 引数エラー、ルートが存在しない・開けない・ディレクトリでない、診断全体を完了できない内部エラー | 2 | 標準出力は空。標準エラーに短い理由だけを出す |
| `--require-complete` で unknown がある | 1 | 完全なレポート |
| `--fail-on` の対象になる fail がある | 1 | 完全なレポート |
| それ以外 | 0 | 完全なレポート |

個々のファイルの構文エラーや読めないファイルは、終了コード 2 ではなく診断結果に含める。終了コード 0 は、指定した判定条件に引っかからなかったことだけを表す。スコアによる暗黙の終了条件はない。

## CI での使い方

GitHub Actions なら、JSON を artifact に残しつつ、critical の指摘でジョブを落とせる。

```yaml
name: harness-doctor
on: [pull_request]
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

JSON の利用側は `message` の文字列で分岐せず、`id` と `status` を使ってほしい。メッセージの文言は版によって改善することがある。ツール自体の失敗は終了コード 2 で、診断で見つかった問題（終了コード 1）とは区別できる。

### JSON の形

スキーマ ID は `harness-doctor/v1`。キー名、型、列挙値、集計方法は固定で、フィールドの削除や意味の変更をするときはメジャー版を上げる。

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

`results` は status（fail、unknown、pass、na の順）、重要度、ID の順に並ぶ。`evidence` はパス、行、フィールドの昇順で、`null` は最後に来る。`remediation` は fail と unknown で必ず文字列、pass と na では `null` になる。

## 対応している技術

| 対象 | 初版で読むもの |
|---|---|
| 指示書 | ルートの `AGENTS.md`、`CLAUDE.md` |
| Skills | `.claude/skills/*/SKILL.md`、`.agents/skills/*/SKILL.md` |
| 言語 | ルートの `package.json`（npm、pnpm、yarn、bun）と `Cargo.toml` |
| 仕様 | `spec.md`、`SPEC.md`、`specs/**/*.md`、`docs/specs/**/*.md` |
| CI | GitHub Actions の `.github/workflows/*.yml` と `*.yaml` |
| ガードレール | `.claude/settings.json`、CODEOWNERS（`.github/`、ルート、`docs/` の順で最初の 1 件） |
| 反復処理 | CC Harness Studio の `.harness/workflows/*.md` の `loop_frames`、仕様の front matter の `worker` |

CI では macOS と Linux（ubuntu-latest）を対象にしている。

## 診断の限界

静的な読み取りでできることには限りがある。初版が判断しないことを先に挙げておく。

- テストが実際に通るか、テストに意味があるか、実行時間や費用。実行を伴う検証は後続の版で扱う
- 自然言語の意味の矛盾。CTX-005 は AGENTS.md と CLAUDE.md が実質同一かどうかだけを見る
- ブランチ保護、必須チェック、CODEOWNERS の承認強制、担当者の実在、AI に渡す実効権限
- 他の言語のビルド、GitHub Actions 以外の CI、モノレポのパッケージごとの評価、ユーザー全体の設定

シェルは解釈しない。CI の `run` は 1 行ずつ空白で区切った先頭のトークンだけを見る。`npm ci && npm test` のようにパイプ、リダイレクト、`&&`、`;`、変数展開を含む行は判定対象外になり、判定に必要なら unknown になる。テストを確実に検出させたいなら、`run: npm test` のように単独の行で書く。認識するテスト呼び出しは npm、pnpm、yarn、bun の `test` と `run test`、それに `cargo test` だけで、`echo npm test` や `npm test:unit` は一致しない。

フックの `"$CLAUDE_PROJECT_DIR"/.claude/hooks/x.sh` のような変数入りのパスも、仕様どおり評価せず unknown にする。`./.claude/hooks/x.sh` と書けば存在を確認できる。

この形式で要件 ID や仕様が見つからなくても、組織に仕様やテストがないという意味ではない。初版が読む場所と書式に沿っていないだけ、という場合もある。

## 個人情報とファイルの扱い

診断はローカルで完結し、外部には何も送らない。テレメトリもない。

読む範囲は上の表のパスに限り、`.git`、`node_modules`、`target`、`dist`、`vendor`、`.next`、`.venv` は列挙しない。`.env`、`.env.*`、`*.pem`、`*.key`、`*.local.*` は、参照先として名前が出てきても本文を開かない。ロックファイル、`@` 参照の参照先、フックが呼ぶスクリプトは、ルート内に通常ファイルとしてあるかどうかだけを確かめ、中身は読まない。

シンボリックリンクはルート引数だけを実体に解決し、その配下ではファイルもディレクトリも追わない。ルートの外は参照しない。ホームディレクトリの設定やグローバルな Git 設定にも依存しない。

出力に含めるのは、ルート相対のパス、行番号、`jobs.test.steps[0].run` のような規定のフィールド位置だけ。ファイル本文、コマンド全文、環境変数の値、認証情報、絶対パス、パーサーの生のエラーは出さない。設定値や参照文字列をメッセージに埋め込むこともしない。端末に表示するパスの制御文字と双方向テキスト制御文字はエスケープする。

1 ファイル 1 MiB、合計 32 MiB、候補ファイル 2,000 件、深さ 12 階層を読み取りの上限にしている。超えた入力は理由つきの unknown になる。

## ライブラリとして使う

コアはライブラリ `harness_doctor` として再利用できる。処理は「読み取り対象の列挙 → 解析済みの事実 → ルール評価 → 集計 → 表示」の順に進み、ルール評価の関数はファイルシステムに触れない。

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

## 開発

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
./target/release/harness doctor tests/fixtures/loop-missing-escalation --only loop --format json
```

コードの構成とルールの追加手順は [AGENTS.md](AGENTS.md) に書いた。受け入れ試験とテストの対応表は [specs/acceptance.md](specs/acceptance.md) にある。このリポジトリ自身も CI で `harness doctor` にかけている。

## ライセンス

[MIT](LICENSE)

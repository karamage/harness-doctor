# ルールリファレンス（v0.1、30 件）

> [English](rules.en.md) · **日本語** · [README へ戻る](../README.ja.md)

各ルールは 1 件の結果だけを返す。違反が複数あれば、1 件の結果の `evidence` にまとめる。ID は以後の版で別の意味に再利用しない。

判定の共通の約束を先に書いておく。

- 「すべて」を求めるルールは、反例が 1 件あれば fail。反例がなく、読めない対象が残っていれば unknown になる
- 「いずれか」で足りるルールは、肯定例が 1 件あれば pass。肯定例がなく、読めない対象が残っていれば unknown になる
- 読めない理由（シンボリックリンク、1 MiB 超過、UTF-8 でない、権限不足、構文不正など）は unknown の `message` に必ず書く。読めないものを「存在しない」とは扱わない
- 構文不正そのものを見るルールは fail にし、その中身に依存する別のルールは unknown にする。CI がない場合は VER-002 が fail で、VER-003〜005 は na になる

「非空」は前後の空白を除いて 1 文字以上ある文字列のこと。Markdown の本文を判定するときは、先頭の YAML front matter（`---` で始まり次の `---` 行まで）を除く。front matter が閉じていなければ構文不正として扱う。

## context　指示と Skills

| ID | 重要度 | pass の条件 | na | 主な unknown |
|---|---|---|---|---|
| CTX-001 | warning | `AGENTS.md` か `CLAUDE.md` の少なくとも一方に非空の本文がある | なし（両方なければ fail） | 指示書が読めない、front matter が閉じていない |
| CTX-002 | critical | 指示書の `@docs/foo.md` 形式の参照がすべてルート内の通常ファイルを指す | 参照がない | 参照先がシンボリックリンクを経由する |
| CTX-003 | warning | すべての SKILL.md の front matter に非空の文字列 `name` と `description` がある | Skills がない | SKILL.md が読めない |
| CTX-004 | warning | Skill の `name`（trim 後）が重複しない | Skill が 2 件未満 | 名前を読めない Skill がある |
| CTX-005 | info | 2 つの指示書が実質同一でない | 片方がない、または本文が空 | 指示書が読めない |

CTX-002 の参照は、コードフェンスの外で空白に区切られたトークンのうち `^@[A-Za-z0-9_./-]+[.]md$` に一致するものだけを数える。`` `@docs/foo.md` `` のようにバッククォートで囲んだ例は対象外になる。日本語の文中に書くときは「詳しくは @docs/foo.md を読む」のように前後へ半角スペースを入れる。「@docs/foo.md、」のように句読点が続くと参照として数えない。絶対パスや、`..` でルートの外に出る参照は、参照先を調べずに fail にする。参照先は再帰的には展開しない。根拠には指示書の行番号だけを出し、参照文字列そのものは出さない。

CTX-005 は空行を除いて各行を trim した行の並びを比べる。`CLAUDE.md` を `@AGENTS.md` だけにする書き方なら pass になる。内容の意味の矛盾は判定しない。

直し方の要点。CTX-001 はビルドとテストの手順、ディレクトリ構成、守るべき規約を書いた `AGENTS.md` を置く。CTX-002 は参照を実在のファイルに直すか、参照先を作る。CTX-003 は各 SKILL.md の先頭に front matter を置き、いつ使う Skill かが分かる `description` を書く。CTX-004 は重複した名前の片方を変える。CTX-005 はどちらかを正本にし、もう片方は参照と差分だけにする。

## environment　開発環境

| ID | 重要度 | pass の条件 | na | 主な unknown |
|---|---|---|---|---|
| ENV-001 | warning | ルートの `package.json`（JSON オブジェクト）と `Cargo.toml`（TOML）のうち、あるものがすべて正しく読める | なし | 両方ない（初版が未対応の技術の可能性）、マニフェストが読めない |
| ENV-002 | warning | Node.js には `package-lock.json`、`npm-shrinkwrap.json`、`pnpm-lock.yaml`、`yarn.lock`、`bun.lock`、`bun.lockb` のいずれか、Rust には `Cargo.lock` がある | どちらの言語もない | ロックファイルがシンボリックリンク |
| ENV-003 | warning | Node.js のロックファイルが 1 種類の実行系にそろい、`packageManager` があればその名前と一致する | Node.js がない、ロックファイルがない | `packageManager` が npm・pnpm・yarn・bun 以外 |
| ENV-004 | info | README（`README.md`、`README.ja.md`）か指示書に、検出した各言語のセットアップ行がある | 対応言語がない | 文書が読めない |

Node.js は `package.json`、Rust は `Cargo.toml` がルートにあることで検出する。両方あれば両方を満たす必要がある。サブパッケージは探さない。ロックファイルは名前と通常ファイルかどうかだけを見て、中身は読まない。npm の 2 種類のロックファイルは同じ系として扱う。

ENV-004 が認識するセットアップ行は、行頭の空白と任意の `$ ` を除いて `npm ci`、`npm install`、`pnpm install`、`yarn install`、`bun install`、`cargo build`、`cargo fetch` で始まる行。コードフェンスの中も数える。

ENV-002 の指摘には例外がある。ロックファイルを配布しない方針のライブラリなら、その方針と照らして判断してほしい。

## specification　検証可能な仕様の手掛かり

| ID | 重要度 | pass の条件 | na | 主な unknown |
|---|---|---|---|---|
| SPC-001 | warning | 仕様ファイルが 1 件以上あり、少なくとも 1 件の本文が非空 | なし | 仕様ファイルが読めない |
| SPC-002 | warning | 本文が非空のすべての仕様に、要件 ID の宣言が 1 件以上ある | 本文が非空の仕様がない | 仕様ファイルが読めない |
| SPC-003 | warning | 要件 ID の宣言がリポジトリ全体で重複しない | 宣言がない | 仕様ファイルが読めない |
| SPC-004 | warning | すべての宣言に検証への紐付けがある | 宣言がない | 仕様ファイルが読めない |

仕様ファイルは `spec.md`、`SPEC.md`、`specs/**/*.md`、`docs/specs/**/*.md`。要件 ID の宣言は、コードフェンスの外で `^\s*[-*+]\s+\*\*([A-Z][A-Z0-9_]*-[0-9]+)\*\*` に一致する行に限る。本文中で `**CSV-001**` に触れても宣言には数えない。

```markdown
- **CSV-001** 1,000件までは同期で出力する。
  - Verify: `npm test -- --test-name-pattern=sync`
- **CSV-002** 1,001件以上はキューに入れる。
  - 検証: test/queue.test.js
```

紐付けは、次の宣言、Markdown の見出し、ファイル末尾のいずれかまでの間にある、字下げした箇条書きの `Verify:`、`Bind:`、`Trace:`、`検証:`、`照合:`、`追跡:` で、同じ行に値があるもの。全角コロンも受け付ける。紐付けた先のテストが存在するか、成功するかは評価しない。外部コマンドも実行しない。

この書式で見つからないことは、組織に仕様やテストがないことを意味しない。

## verification　テストと CI

| ID | 重要度 | pass の条件 | na | 主な unknown |
|---|---|---|---|---|
| VER-001 | warning | Node.js は `scripts.test` が実際のテストを指す。Rust は `Cargo.toml` に `[package]` がある | 対応言語がない | 仮想ワークスペースだけ、マニフェストが読めない |
| VER-002 | warning | `.github/workflows/*.yml`（`*.yaml`）が 1 件以上あり、すべてトップレベルがマッピングで、空でない `jobs` マッピングを持つ | なし（ない場合は「GitHub Actions未検出」として fail） | ワークフローが読めない |
| VER-003 | warning | いずれかのワークフローの `run` にテスト呼び出しがある | CI がない | 複雑なシェル行、`${{ }}` の式、再利用ワークフロー、構文不正 |
| VER-004 | critical | 検出したテストステップと親ジョブの `continue-on-error` が未指定か `false` | テスト呼び出しがない | `continue-on-error` が式や文字列 |
| VER-005 | warning | テスト呼び出しのあるワークフローの少なくとも 1 件が `pull_request` で起動する | テスト呼び出しがない | テスト呼び出しの検出自体ができない |

VER-001 では、`scripts.test` が空、`npm init` 既定の `Error: no test specified` を含む、trim 後に `true` や `exit 0` のいずれかなら fail になる。テストの件数や実効性は見ない。

テスト呼び出しは、`run` を 1 行ずつ trim し、空白で区切った先頭のトークンで判定する。`npm`、`pnpm`、`yarn`、`bun` の直後に `test` か `run test`、または `cargo test`。後ろの引数は自由で、`npm test -- --coverage` や `cargo test --locked` は一致する。`echo npm test`、`npm test:unit`、`npm run test:ci` は一致しない。`#` で始まる行は無視する。

パイプ、リダイレクト、`&&`、`||`、`;`、変数展開、先頭の環境変数代入（`CI=1 npm test`）を含む行は判定対象外の複雑な行になる。その行にテスト呼び出しらしい区切りがあるときや、コマンドそのものが `$CMD` や `${{ matrix.cmd }}` のような式のときに限り、テストが隠れている可能性があるとして unknown の根拠にする。`echo "$X" >> out` のような行は判定に影響しない。

YAML は 1.2 として読むので、引用符なしの `on:` も文字列のキーになる。`on` は文字列、配列の要素、マッピングのキーのどれでも `pull_request` を認める。`jobs.*.uses` の再利用ワークフローは追跡しない。`actions/checkout` などの `steps[].uses` はテスト呼び出しに数えない。

## guardrails　設定と変更管理

| ID | 重要度 | pass の条件 | na | 主な unknown |
|---|---|---|---|---|
| GRD-001 | warning | `.claude/settings.json` が JSON オブジェクトで、`hooks` と `permissions` があればオブジェクト | 設定ファイルがない | 設定ファイルが読めない |
| GRD-002 | critical | `hooks.<event>[].hooks[]` の `type: command` が静的に参照するローカルスクリプトがすべて通常ファイル | 設定やフックがない、スクリプトを呼ぶフックがない | 変数・引用符・絶対パスを含むパス、ルート外参照、配列構造の不正 |
| GRD-003 | warning | `permissions.allow` に trim 後が `*`、`Bash`、`Bash(*)` の要素がない | `permissions.allow` がない | `allow` が配列でない |
| GRD-004 | info | 最初に見つかった CODEOWNERS に、空行とコメント以外で 2 トークン以上の行がある | なし（全部なければ fail） | CODEOWNERS が読めない |

GRD-002 が扱うのは、`./path/to/hook.sh` の直接呼び出しと、`sh`、`bash`、`node`、`python3` の直後に来る相対パス。後ろの単純な引数は許す。`npx prettier --write .` のような通常のコマンドは無視する。`"$CLAUDE_PROJECT_DIR"/.claude/hooks/x.sh` は変数を含むので評価せず unknown にする。スクリプトの中身と実行権限は検査しないし、もちろん起動もしない。

GRD-003 は、設定上の広い許可の候補を報告するだけで、実際にどの権限が効くかは断定しない。

GRD-004 は `.github/CODEOWNERS`、`CODEOWNERS`、`docs/CODEOWNERS` の順で最初に見つかった 1 件だけを読む。GitHub と同じ順番だ。承認の強制や担当者の実在は確認しない。

## loop　反復の上限と引き継ぎ

CC Harness Studio のワークフロー（`.harness/workflows/*.md`）の front matter にある `loop_frames` 配列の各要素を 1 フレームとして数える。仕様の front matter に非空の `worker` があれば、その仕様を 1 ワーカーとして数え、同じ front matter の `max_iterations` と `stuck_threshold` を見る。

```yaml
loop_frames:
  - max_iterations: 3
    exit_condition: npm test が成功する
    escalation_target: テックリードに失敗ログと差分を渡す
    progress_file: .harness/progress/fix.md
```

明示されたキーだけを見る。Mermaid の図からループを推測したり、既定値を補ったりはしない。ファイルがあっても宣言がなければ各ルールは na、front matter が壊れていて宣言の有無が分からなければ unknown になる。

| ID | 重要度 | pass の条件 | na |
|---|---|---|---|
| LOP-001 | critical | すべてのフレームとワーカーに正の整数の `max_iterations` が明示されている | 宣言がない |
| LOP-002 | warning | すべてのフレームに非空の `exit_condition` がある | フレームがない（ワーカーだけを含む） |
| LOP-003 | warning | すべてのフレームに非空の `escalation_target` がある | フレームがない（ワーカーだけを含む） |
| LOP-004 | warning | すべてのワーカーの `stuck_threshold` が正の整数で、`max_iterations` 以下 | ワーカーがない |

LOP-001 では、未指定、0、負の数、小数、文字列の `"3"` はすべて fail。ただし、実行時に上限が存在しないとまでは断定しない。LOP-004 で `max_iterations` が正の整数でなく比較できない場合は unknown になる。

## observability　後から確認できる記録

| ID | 重要度 | pass の条件 | na |
|---|---|---|---|
| OBS-001 | info | すべてのフレームに非空の `progress_file` がある | フレームがない |
| OBS-002 | info | テスト呼び出しを含むワークフローのいずれかに、`actions/upload-artifact@` で始まる `uses` と非空の `with.path` を持つステップがある | テスト呼び出しがない |
| OBS-003 | info | テスト呼び出しを含むワークフローのいずれかの `run` に `$GITHUB_STEP_SUMMARY` か `${GITHUB_STEP_SUMMARY}` がある | テスト呼び出しがない |
| OBS-004 | info | テストを呼ぶすべてのステップに非空の `name` か `id` がある | テスト呼び出しがない |

OBS-002〜004 は VER-003 と同じ検出結果を使う。テスト呼び出しの検出自体ができなければ unknown になる。記録の仕組みがあることだけを見て、ログの中身や保存の成否は断定しない。OBS-001 も、進捗ファイルが既に作られたかは問わない。

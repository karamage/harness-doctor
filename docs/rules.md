# ルールリファレンス（v0.2、43 件）

> [English](rules.en.md) · **日本語** · [README へ戻る](../README.ja.md)

各ルールは 1 件の結果だけを返す。違反が複数あれば、1 件の結果の `evidence` にまとめる。ID は以後の版で別の意味に再利用しない。v0.2 で追加したルールは表の ID に †を付けた。どのルールも `harness explain <ID>` で端末から読める。

判定の共通の約束を先に書いておく。

- 「すべて」を求めるルールは、反例が 1 件あれば fail。反例がなく、読めない対象が残っていれば unknown になる
- 「いずれか」で足りるルールは、肯定例が 1 件あれば pass。肯定例がなく、読めない対象が残っていれば unknown になる
- 読めない理由（シンボリックリンク、1 MiB 超過、UTF-8 でない、権限不足、構文不正など）は unknown の `message` に必ず書く。読めないものを「存在しない」とは扱わない
- 構文不正そのものを見るルールは fail にし、その中身に依存する別のルールは unknown にする。CI がない場合は VER-002 が fail で、VER-003〜006 は na になる

「非空」は前後の空白を除いて 1 文字以上ある文字列のこと。Markdown の本文を判定するときは、先頭の YAML front matter（`---` で始まり次の `---` 行まで）を除く。front matter が閉じていなければ構文不正として扱う。

## context　指示と Skills

| ID | 重要度 | pass の条件 | na | 主な unknown |
|---|---|---|---|---|
| CTX-001 | warning | `AGENTS.md` か `CLAUDE.md` の少なくとも一方に非空の本文がある | なし（両方なければ fail） | 指示書が読めない、front matter が閉じていない |
| CTX-002 | critical | 指示書の `@docs/foo.md` 形式の参照がすべてルート内の通常ファイルを指す | 参照がない | 参照先がシンボリックリンクを経由する |
| CTX-003 | warning | すべての SKILL.md の front matter に非空の文字列 `name` と `description` がある | Skills がない | SKILL.md が読めない |
| CTX-004 | warning | Skill の `name`（trim 後）が重複しない | Skill が 2 件未満 | 名前を読めない Skill がある |
| CTX-005 | info | 2 つの指示書が実質同一でない | 片方がない、または本文が空 | 指示書が読めない |
| CTX-006† | warning | `CLAUDE.md` がバッククォートの外の `@AGENTS.md` で読み込むか、`AGENTS.md` と実質同一 | 片方がない | `CLAUDE.md` が読めない、front matter が閉じていない |
| CTX-007† | warning | すべての指示書が 32 KiB（32,768 バイト）以内 | 指示書がない | 指示書が 1 MiB 超過以外の理由で読めない |
| CTX-008† | warning | 指示書と SKILL.md のリポジトリ内への相対リンクがすべて実在するファイルかディレクトリを指す | 相対リンクがない | リンク先がシンボリックリンク、ルート外、`%` や `\` を含む |
| CTX-009† | warning | パス別のルールファイルの front matter が閉じていて、適用範囲のキーが正しい型 | ルールファイルがない | ルールファイルが読めない |
| CTX-010† | warning | 指示書のいずれかにテストか検証のコマンドがある | 指示書がない | 指示書が読めず、ほかに肯定例がない |

CTX-002 の参照は、コードフェンスの外で空白に区切られたトークンのうち `^@[A-Za-z0-9_./-]+[.]md$` に一致するものだけを数える。`` `@docs/foo.md` `` のようにバッククォートで囲んだ例は対象外になる。日本語の文中に書くときは「詳しくは @docs/foo.md を読む」のように前後へ半角スペースを入れる。「@docs/foo.md、」のように句読点が続くと参照として数えない。絶対パスや、`..` でルートの外に出る参照は、参照先を調べずに fail にする。参照先は再帰的には展開しない。根拠には指示書の行番号だけを出し、参照文字列そのものは出さない。

CTX-005 は空行を除いて各行を trim した行の並びを比べる。`CLAUDE.md` を `@AGENTS.md` だけにする書き方なら pass になる。内容の意味の矛盾は判定しない。

CTX-006 は、Claude Code が `AGENTS.md` を読むかどうかを見る。Claude Code は `CLAUDE.md` があると `AGENTS.md` を自動では読まないので、両方を置くなら `CLAUDE.md` に `@AGENTS.md` を書く必要がある。参照の数え方は CTX-002 と同じで、`./AGENTS.md` も同じ参照として扱う。バッククォートやコードフェンスの中の `@AGENTS.md` は Claude Code にとってただの文字列なので、その行を根拠に fail にする。内容を丸ごと複製した `CLAUDE.md` は読み込みとしては足りるので pass にし、複製そのものは CTX-005 が指摘する。

CTX-007 の 32 KiB は Codex CLI が既定で読む指示書の上限（`project_doc_max_bytes`）で、超えた分は読まれない。Claude Code も長い指示書ほど守られにくくなる。1 MiB を超えて読めない指示書は 32 KiB も超えているので fail にする。

CTX-008 は、コードフェンスとコードスパンの外にある `[文言](相対パス)`、画像の `![代替](相対パス)`、参照定義の `[id]: 相対パス` を数える。`#見出し` や `?` 以降は外してから調べる。`http:` などのスキームを持つリンク、`#` だけのリンク、`mailto:` は対象外。`/` で始まるリンクはルートから、それ以外は書かれたファイルのディレクトリから解決する。リンク先は lstat で存在だけを確かめ、中身は読まない。根拠には行番号だけを出し、リンク先の文字列は出さない。

CTX-009 が読むルールファイルは次の 3 種類。

| 場所 | 適用範囲のキー | 求める型 |
|---|---|---|
| `.claude/rules/**/*.md` | `paths` | 文字列か、文字列の配列 |
| `.github/instructions/**/*.instructions.md` | `applyTo` | 文字列か、文字列の配列 |
| `.cursor/rules/**/*.mdc` | `globs`、`alwaysApply` | `globs` は任意、`alwaysApply` は `true` か `false` |

`.claude/rules` と `.github/instructions` の front matter は YAML として読むので、引用符なしの `paths: **/*.ts` は YAML のエイリアスとして解析できず fail になる。`.cursor/rules` の `.mdc` は引用符なしのグロブを書く慣習があるため、`key: value` の行として読み、`alwaysApply` の値だけを検査する。front matter のないファイルは常に読み込まれるルールとして pass に数える。

CTX-010 が認識する検証コマンドは、コードフェンスの行、本文の行、コードスパンの中身のうち、先頭のトークンが次で始まるもの。`npm`・`pnpm`・`yarn`・`bun` の `test` と `run test*`・`run check*`・`run verify*`・`run ci*`、`cargo test`・`cargo nextest`・`cargo check`・`cargo clippy`、`make`・`just`・`task`・`mise` の `test*`・`check*`・`verify*`・`ci*`、`pytest`、`python -m pytest`、`go test`、`deno test`、`mvn test`、`gradle test`、`dotnet test`、`bundle exec rspec`、`pre-commit run`、`ruff check`・`eslint`・`tsc --noEmit` などのリンター、そして `./scripts/verify.sh` や `python tools/lint.py` のように、ディレクトリ付きのパスでファイル名に test・check・verify・lint・validate を含むスクリプトの呼び出し。npm 系と `make` 系の名前には `lint*`・`validate*`・`typecheck*` も認める。エージェントは書かれた検証手順で自分の変更を確かめるので、手順がなければ「終わった」の判断を推測に頼ることになる。

直し方の要点。CTX-001 はビルドとテストの手順、ディレクトリ構成、守るべき規約を書いた `AGENTS.md` を置く。CTX-002 は参照を実在のファイルに直すか、参照先を作る。CTX-003 は各 SKILL.md の先頭に front matter を置き、いつ使う Skill かが分かる `description` を書く。CTX-004 は重複した名前の片方を変える。CTX-005 はどちらかを正本にし、もう片方は参照と差分だけにする。CTX-006 は `CLAUDE.md` の先頭に、バッククォートで囲まない `@AGENTS.md` の行を置く。CTX-007 は詳細を `docs/` やパス別のルールファイルに移し、指示書には索引を残す。CTX-008 はリンクを移動先に直す。CTX-009 は適用範囲の値を引用符で囲むか配列にする。CTX-010 は変更後に通すテストやリントのコマンドを指示書に書く。

## environment　開発環境

| ID | 重要度 | pass の条件 | na | 主な unknown |
|---|---|---|---|---|
| ENV-001 | warning | ルートの `package.json`（JSON オブジェクト）と `Cargo.toml`（TOML）のうち、あるものがすべて正しく読める | なし | 両方ない（初版が未対応の技術の可能性）、マニフェストが読めない |
| ENV-002 | warning | Node.js には `package-lock.json`、`npm-shrinkwrap.json`、`pnpm-lock.yaml`、`yarn.lock`、`bun.lock`、`bun.lockb` のいずれか、Rust には `Cargo.lock` がある | どちらの言語もない | ロックファイルがシンボリックリンク |
| ENV-003 | warning | Node.js のロックファイルが 1 種類の実行系にそろい、`packageManager` があればその名前と一致する | Node.js がない、ロックファイルがない | `packageManager` が npm・pnpm・yarn・bun 以外 |
| ENV-004 | info | README（`README.md`、`README.ja.md`）か指示書に、検出した各言語のセットアップ行がある | 対応言語がない | 文書が読めない |
| ENV-005† | warning | 指示書の `<npm\|pnpm\|yarn\|bun> run <名前>` と `make <ターゲット>` がすべてルートに定義されている | 該当するコマンドがない、またはルートに `package.json` も Makefile もない | マニフェストが読めない、Makefile がターゲットを確定できない書き方 |
| ENV-006† | warning | 指示書のインストールコマンドがロックファイルと同じパッケージマネージャを使う | Node.js がない、実行系を 1 つに特定できない、インストールコマンドがない | 指示書が読めない |
| ENV-007† | info | 検出した各言語の実行環境の版がリポジトリで固定されている | 対応言語がない | 版の指定ファイルが読めない |

Node.js は `package.json`、Rust は `Cargo.toml` がルートにあることで検出する。両方あれば両方を満たす必要がある。サブパッケージは探さない。ロックファイルは名前と通常ファイルかどうかだけを見て、中身は読まない。npm の 2 種類のロックファイルは同じ系として扱う。

ENV-004 が認識するセットアップ行は、行頭の空白と任意の `$ ` を除いて `npm ci`、`npm install`、`pnpm install`、`yarn install`、`bun install`、`cargo build`、`cargo fetch` で始まる行。コードフェンスの中も数える。

ENV-002 の指摘には例外がある。ロックファイルを配布しない方針のライブラリなら、その方針と照らして判断してほしい。

ENV-005 は、指示書に書かれたコマンドが今も動くかを静的に照合する。対象は CTX-010 と同じ場所のコマンドで、`npm run build`、`pnpm run lint`、`npm test`・`pnpm test`・`yarn test`（`scripts.test` を見る）と、`make test` のような `make` の最初のターゲット。`--workspace`、`--filter`、`-C`、`--prefix` などで別のパッケージを指すコマンドと、`make -C` や `make -f` は照合しない。Makefile は `GNUmakefile`、`makefile`、`Makefile` の順に最初の 1 件を読む。`include`、パターンルール、変数を含むターゲット名がある Makefile ではターゲットを確定できないので、書かれたターゲットが見つかれば pass に数え、見つからなければ fail ではなく unknown にする。名前を変えたスクリプトが指示書に残っていると、エージェントは失敗するコマンドを繰り返す。

ENV-006 は、ロックファイル（ENV-003 と同じ判定）か `packageManager` で特定した実行系と、指示書の `<npm|pnpm|yarn|bun> install`（パッケージ名の引数なし）、`<実行系> ci`、引数のない `yarn` を比べる。`-g` を付けたグローバルインストールと `npx` は数えない。違うマネージャでインストールすると、別のロックファイルが生まれて依存の版がずれる。

ENV-007 が認める版の固定は次のとおり。中身は読むが、版の値が正しいかは問わない。

| 言語 | 認める指定 |
|---|---|
| Node.js | `.nvmrc`、`.node-version`、`.tool-versions` の `nodejs`・`node` の行、`mise.toml`・`.mise.toml` の `node`、`package.json` の `engines.node`・`volta.node` |
| Rust | `rust-toolchain`、`rust-toolchain.toml`、`.tool-versions` の `rust` の行、`mise.toml`・`.mise.toml` の `rust`、`Cargo.toml` の `package.rust-version`・`workspace.package.rust-version` |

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
| VER-006† | critical | テストを呼ぶ行が、失敗を打ち消す後続を持たない | テスト呼び出しがない | パイプの終了コードを決めるシェルを特定できない |

VER-001 では、`scripts.test` が空、`npm init` 既定の `Error: no test specified` を含む、trim 後に `true` や `exit 0` のいずれかなら fail になる。テストの件数や実効性は見ない。

テスト呼び出しは、`run` を 1 行ずつ trim し、空白で区切った先頭のトークンで判定する。`npm`、`pnpm`、`yarn`、`bun` の直後に `test` か `run test`、または `cargo test`。後ろの引数は自由で、`npm test -- --coverage` や `cargo test --locked` は一致する。`echo npm test`、`npm test:unit`、`npm run test:ci` は一致しない。`#` で始まる行は無視する。

パイプ、リダイレクト、`&&`、`||`、`;`、変数展開、先頭の環境変数代入（`CI=1 npm test`）を含む行は判定対象外の複雑な行になる。その行にテスト呼び出しらしい区切りがあるときや、コマンドそのものが `$CMD` や `${{ matrix.cmd }}` のような式のときに限り、テストが隠れている可能性があるとして unknown の根拠にする。`echo "$X" >> out` のような行は判定に影響しない。ただし、末尾に `2>&1` だけが付いたテスト呼び出しと、VER-006 が扱う `|| true` やパイプが後ろに続くテスト呼び出しは、複雑な行でもテスト呼び出しとして数える。

VER-006 は、テスト呼び出しの後ろに次のものが続く行を fail にする。

- `|| true`、`|| :`、`|| exit 0`、`|| echo ...` のように、失敗しても成功で終わる後続
- `npm test | tee test.log` のようなパイプで、ステップのシェルに pipefail がないもの

GitHub Actions は、`shell` を書かないステップを Linux と macOS で `bash -e {0}` として実行し、パイプの終了コードは最後のコマンドのものになる。`shell: bash` と書けば `bash --noprofile --norc -eo pipefail {0}` になる。そこで、ステップ、ジョブの `defaults.run.shell`、ワークフローの `defaults.run.shell` の順に最初に見つかった `shell` を使い、`bash` か `pipefail` を含むものは安全、`sh` や `bash {0}` は危険とみなす。`shell` がなければ `runs-on` を見て、Windows でなければ危険、Windows（既定は PowerShell）や式で決まらない場合は unknown にする。同じ `run` の前の行に `set -o pipefail`（`set -euo pipefail` なども）があれば、そのあとのパイプは安全とみなす。末尾の `2>&1` だけでは終了コードが変わらないので、`cargo test 2>&1` はそのままテスト呼び出しに数える。`runs-on: ${{ matrix.os }}` は、`include` を使わない素の配列の matrix に限って展開する。このような行も VER-003 ではテスト呼び出しに数える。テストの存在と、失敗が握りつぶされていることを両方報告するためだ。

YAML は 1.2 として読むので、引用符なしの `on:` も文字列のキーになる。`on` は文字列、配列の要素、マッピングのキーのどれでも `pull_request` を認める。`jobs.*.uses` の再利用ワークフローは追跡しない。`actions/checkout` などの `steps[].uses` はテスト呼び出しに数えない。

## guardrails　設定と変更管理

| ID | 重要度 | pass の条件 | na | 主な unknown |
|---|---|---|---|---|
| GRD-001 | warning | `.claude/settings.json` が JSON オブジェクトで、`hooks` と `permissions` があればオブジェクト | 設定ファイルがない | 設定ファイルが読めない |
| GRD-002 | critical | `hooks.<event>[].hooks[]` の `type: command` が静的に参照するローカルスクリプトがすべて通常ファイル | 設定やフックがない、スクリプトを呼ぶフックがない | 変数・引用符・絶対パスを含むパス、ルート外参照、配列構造の不正 |
| GRD-003 | warning | `permissions.allow` に trim 後が `*`、`Bash`、`Bash(*)` の要素がない | `permissions.allow` がない | `allow` が配列でない |
| GRD-004 | info | 最初に見つかった CODEOWNERS に、空行とコメント以外で 2 トークン以上の行がある | なし（全部なければ fail） | CODEOWNERS が読めない |
| GRD-005† | warning | 共有設定が権限確認とサンドボックスを無効にしていない | `.claude/settings.json` も `.codex/config.toml` もない | 設定ファイルが読めない、構文不正 |
| GRD-006† | critical | ハーネスの入力に、既知の形式のシークレットが平文で書かれていない | 検査する入力がない | 入力が読めない |
| GRD-007† | warning | すべての MCP サーバーの定義に接続方法があり、安全でない・非推奨の設定がない | MCP の設定がない | 設定ファイルが読めない |
| GRD-008† | info | 最初に見つかった CODEOWNERS が、CI ワークフロー・指示書・`.claude/settings.json` のすべてに担当者を割り当てている | CODEOWNERS がない、守る対象がない | CODEOWNERS が読めない |

GRD-002 が扱うのは、`./path/to/hook.sh` の直接呼び出しと、`sh`、`bash`、`node`、`python3` の直後に来る相対パス。後ろの単純な引数は許す。`npx prettier --write .` のような通常のコマンドは無視する。`"$CLAUDE_PROJECT_DIR"/.claude/hooks/x.sh` は変数を含むので評価せず unknown にする。スクリプトの中身と実行権限は検査しないし、もちろん起動もしない。

GRD-003 は、設定上の広い許可の候補を報告するだけで、実際にどの権限が効くかは断定しない。

GRD-004 は `.github/CODEOWNERS`、`CODEOWNERS`、`docs/CODEOWNERS` の順で最初に見つかった 1 件だけを読む。GitHub と同じ順番だ。承認の強制や担当者の実在は確認しない。

GRD-005 が報告するのは次の 3 つ。

- `.claude/settings.json` の `permissions.defaultMode` が `"bypassPermissions"`。Claude Code は v2.1.257 以降、プロジェクトの設定にあるこの値を無視するが、古い版では効く
- `hooks` のコマンドに `--dangerously-skip-permissions` か `--dangerously-bypass-approvals-and-sandbox` がある
- `.codex/config.toml` のトップレベルか `profiles.*` の `sandbox_mode` が `"danger-full-access"`

どれもリポジトリをクローンした全員に効く設定で、確認なしの実行を個人の判断から外してしまう。

GRD-006 は、指示書、`.claude/settings.json`、`.codex/config.toml`、MCP の設定、SKILL.md、ルールファイル、CI ワークフローを 1 行ずつ調べる。認めるのは誤検知の少ない形式に限る。`ghp_`・`github_pat_` などの GitHub トークン、`sk-ant-`、`sk-proj-`、`AKIA` で始まる AWS のアクセスキー、`xox[bpas]-` の Slack トークン、`AIza` の Google API キー、`glpat-`、`npm_`、`sk_live_` などの決まった接頭辞と長さを持つ値、`-----BEGIN ... PRIVATE KEY-----`、そして `Authorization: Bearer` に続く変数でない値。`xxxx`、`your-token`、`<TOKEN>`、`${VAR}` のようなプレースホルダーは数えない。値はメモリに残さず、根拠にはファイルと行番号だけを出す。`.env` などの秘密のファイルは、これまでどおり開かない。

GRD-007 は、`.mcp.json` と `.cursor/mcp.json` の `mcpServers`、`.vscode/mcp.json` の `servers`、`.codex/config.toml` の `[mcp_servers.*]` を読み、各サーバーを次の観点で調べる。サーバーは起動しない。

| 問題 | 条件 |
|---|---|
| 構造 | 設定が JSON として読めない、サーバーの一覧がオブジェクトでない |
| 接続方法なし | `command` も `url` もない |
| 平文の HTTP | `url` が `http://` で、`localhost`・`127.0.0.1`・`::1` 以外を指す |
| SSE | `type` が `"sse"`、または `url` のパスが `/sse` で終わる（SSE は非推奨。Streamable HTTP を使う） |
| アーカイブ済み | `@modelcontextprotocol/server-github`、`-postgres`、`-slack` など、公式リポジトリでアーカイブされた参照サーバーを起動する |
| 置き場所 | Claude Code が読まない `.claude/mcp.json` がある（プロジェクト用はルートの `.mcp.json`） |

GRD-008 は、エージェントが自分の合格基準を書き換えられないかを見る。CI ワークフロー、指示書、`.claude/settings.json` のうち存在するものが、CODEOWNERS の最後に一致した行で担当者を持つかを GitHub と同じ規則（後の行が優先、`/` で始まるパターンはルートに固定、`**` は任意の深さ）で判定する。担当者のない行に最後に一致したファイルは担当者なしと数える。ブランチ保護で Code Owner のレビューが必須かは確認できない。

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

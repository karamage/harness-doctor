# Changelog

## 0.2.0

7 領域・43 ルールに拡張し、CI とコーディングエージェントに結果を渡す手段を増やした。JSON は `harness-doctor/v1` のまま（キーと型は変えていない）。

新しいルール（13 件）

- CTX-006 Claude Code が `AGENTS.md` を読み込むか（`CLAUDE.md` のバッククォート内の `@AGENTS.md` を検出）
- CTX-007 指示書が 32 KiB 以内か（Codex CLI の既定の読み込み上限）
- CTX-008 指示書と SKILL.md の相対リンク切れ
- CTX-009 `.claude/rules`、`.cursor/rules`、`.github/instructions` の front matter
- CTX-010 指示書にテストか検証のコマンドがあるか
- ENV-005 指示書の `npm run <script>` と `make <target>` がルートに定義されているか
- ENV-006 指示書のインストール手順がロックファイルと同じパッケージマネージャか
- ENV-007 Node.js と Rust の版がリポジトリで固定されているか
- VER-006（critical）`|| true` や pipefail のないパイプによるテスト失敗の握りつぶし
- GRD-005 `bypassPermissions`、`--dangerously-skip-permissions`、Codex の `danger-full-access`
- GRD-006（critical）ハーネスの入力にある平文のシークレット（値は出力しない）
- GRD-007 MCP サーバーの定義（接続方法、平文の HTTP、SSE、アーカイブ済みサーバー、置き場所）
- GRD-008 CI ワークフロー・指示書・エージェント設定のコードオーナー

出力と CLI

- `--format sarif`（SARIF 2.1.0、`partialFingerprints`）、`--format github`（注釈）、`--format markdown`（ジョブサマリー・PR コメント）、`--format prompt`（コーディングエージェント向けの修正依頼文）
- `--baseline <FILE>` で既存の指摘を受け入れ、新しい指摘だけで落とす
- `--skip <ID>` と `--min-score <N>`
- `harness rules` と `harness explain <ID>`（docs/rules.md を同梱してオフラインで表示）
- 同梱の GitHub Action（`action.yml`）。リリースのバイナリを SHA256SUMS で検証し、注釈・ジョブサマリー・SARIF のアップロードまで行う
- リリースに Linux aarch64 のバイナリを追加

挙動の変更

- `CLAUDE.md -> AGENTS.md` のシンボリックリンクを、リンクの文字列（readlink）だけで同じファイルの別名として扱う。リンク先はたどらない
- `|| true` などで終わるテストの行と、末尾に `2>&1` だけが付いたテストの行を VER-003 のテスト呼び出しに数えるようにした（失敗の握りつぶしは VER-006 が報告する）
- 空ディレクトリの結果は na が 25 件から 38 件に増える。例B（`continue-on-error`）の verification の充足率は 80 から 83 になる

## 0.1.0

初版。

- `harness doctor` による 7 領域・30 ルールの静的診断
- 日本語のターミナル表示（`--verbose` で全ルールと全根拠）と JSON v1（`harness-doctor/v1`）
- `--only`、`--fail-on`、`--require-complete` による終了コードの制御
- 読み取り専用、ネットワーク・子プロセス・書き込みなし、シンボリックリンクを追わない読み取り
- 30 ルールすべてを満たす見本 `examples/ready`

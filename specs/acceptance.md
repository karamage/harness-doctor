# 受け入れ試験と自動テストの対応

初版の受け入れ試験（例A〜D と AT-01〜15）と v0.2 の追加機能を、要件IDとして宣言し、それを確かめる自動テストに紐付ける。`cargo test --locked` ですべて実行される。harness-doctor 自身もこのファイルを SPC-001〜004 の入力として読む。

## 例示シナリオ

- **EX-1** 反復上限はあるが引き継ぎ先がない（例A）。`--only loop` で LOP-001/002 は pass、003 は fail、004 は na。score 66、coverage 100。JSON は tests/expected/loop-missing-escalation.json と一致する。
  - Verify: `cargo test --test contract example_a`
- **EX-2** CIにテストがあるが失敗を許容している（例B）。VER-004 だけが fail で終了コード 1。ジョブ側の指定や引用符なしの `on` でも同じ結果になる。
  - Verify: `cargo test --test contract example_b`
- **EX-3** 空ディレクトリ（例C）。fail 4件、unknown 1件、na 38件。score 0、coverage 80。
  - Verify: `cargo test --test contract example_c`
- **EX-4** 仕様の重複と検証漏れ（例D）。SPC-003 は2行目と4行目、SPC-004 は4行目を根拠に fail。
  - Verify: `cargo test --test contract example_d_duplicate_ids_and_missing_binding`

## 追加の必須試験

- **AT-01** 43ルールの登録表。IDに重複がなく、領域別の件数は 10、7、4、6、8、4、4。critical は CTX-002、VER-004、VER-006、GRD-002、GRD-006、LOP-001 の6件。各ルールに成立・不成立のテストがある。
  - Verify: `cargo test --test contract at01_registry`
  - Verify: `cargo test --test rules`
- **AT-02** フェンス外の `@docs/missing.md` で CTX-002 が fail、フェンス内の参照は根拠に含めない。参照先を作ると pass。
  - Verify: `cargo test --test rules ctx002_and_at02`
- **AT-03** ルート外への参照は fail、ルート内のリンクを経由する参照は unknown。外部の本文やパスを出力しない。
  - Verify: `cargo test --test rules at03_outside_and_linked_references`
- **AT-04** 壊れたCIのYAMLだけを置くと VER-002 は fail、VER-003〜005 は unknown。`--require-complete` で終了コード 1。
  - Verify: `cargo test --test rules ver002_and_at04`
- **AT-05** フックのスクリプトは存在だけを確かめ、起動しない。実行前後でファイルの一覧と内容が一致する。
  - Verify: `cargo test --test cli at05_hook_scripts_are_checked_but_never_run`
- **AT-06** 設定値、本文、絶対パス、パーサーの生エラーは、human、verbose、JSON、stderr のどれにも出ない。
  - Verify: `cargo test --test cli at06`
- **AT-07** 1 MiB ちょうどの指示書は読み、1 バイト超えると上限超過を理由に unknown。
  - Verify: `cargo test --test rules at07_one_mebibyte_boundary`
- **AT-08** 絶対パスやファイルの作成順が違っても JSON はバイト単位で一致し、stdout に装飾やログが混ざらない。
  - Verify: `cargo test --test contract at08_byte_identical_json_across_paths_and_creation_order`
- **AT-09** `--fail-on never` は critical の指摘を残したまま終了コード 0。`--only loop` は4件だけを返す。
  - Verify: `cargo test --test cli at09_fail_on_never_keeps_the_finding_and_exits_0`
- **AT-10** 存在しないルート、通常ファイル、未知のフラグ、未対応の format は終了コード 2 で stdout は空。ヘルプとバージョンは 0。
  - Verify: `cargo test --test cli at10`
- **AT-11** Node と Rust が同居し Cargo.lock がないと ENV-002 が fail。Node のロックが2系統になると ENV-003 も fail。各IDの結果は1件。
  - Verify: `cargo test --test rules env002_and_at11`
- **AT-12** CIのテスト行が `echo npm test`、再利用ワークフローだけ、`cargo test --locked` のとき、VER-003 は順に fail、unknown、pass。
  - Verify: `cargo test --test rules ver003_and_at12`
- **AT-13** 上限が文字列の `"3"` なら LOP-001 は fail。front matter の閉じ行がなければ unknown。
  - Verify: `cargo test --test rules lop001_and_at13`
- **AT-14** 空ディレクトリに `--fail-on never --require-complete` で終了コード 1。na だけなら 0。
  - Verify: `cargo test --test cli at14_require_complete_beats_fail_on_never`
- **AT-15** 確認済みの反例と未読のファイルが並ぶとき、「すべて」のルールは fail を、「いずれか」のルールは pass を維持する。
  - Verify: `cargo test --test rules at15_counterexample_and_positive_survive_unreadable_files`

## このリポジトリ独自の保証

- **QA-1** 同梱の examples/ready はすべてのルールを満たす。
  - Verify: `cargo test --test contract bundled_ready_example_passes_every_rule`
- **QA-2** fail と unknown には必ず具体的な改善案があり、pass と na には改善案がない。
  - Verify: `cargo test --test contract every_fail_and_unknown_explains_how_to_fix`
- **QA-3** シンボリックリンク、権限不足、深さや件数の上限で読めない入力は、存在しないではなく unknown になる。
  - Verify: `cargo test --test rules symlinked_inputs_are_unknown_not_missing`
  - Verify: `cargo test --test rules candidate_limit_is_reported`
- **QA-4** docs/rules.md にすべてのルールの表の行があり、`harness explain` がそれを表示する。
  - Verify: `cargo test --lib explain`
  - Verify: `cargo test --test cli rules_and_explain_subcommands`

## v0.2 の追加機能

- **V2-01** CLAUDE.md がバッククォート内の `@AGENTS.md` しか持たないと CTX-006 は fail、裸の `@AGENTS.md` かシンボリックリンクなら pass。
  - Verify: `cargo test --test rules ctx006_claude_code_sees_agents_md`
  - Verify: `cargo test --test rules claude_md_symlinked_to_agents_md_is_one_file`
- **V2-02** `npm test || true` と、pipefail のないシェルでの `cargo test | tee` は VER-006 が fail。`shell: bash` なら pass。
  - Verify: `cargo test --test rules ver006_swallowed_test_failures`
- **V2-03** 既知の形式のトークンは GRD-006 で fail になり、値はどの出力形式にも出ない。
  - Verify: `cargo test --test rules grd006_plain_text_secrets`
  - Verify: `cargo test --test cli secrets_are_reported_without_their_value`
- **V2-04** 指示書の古いスクリプト名と、ロックファイルと違うパッケージマネージャを指摘する。文中で禁止として引用したコマンドは数えない。
  - Verify: `cargo test --test rules env005_documented_scripts_exist`
  - Verify: `cargo test --test rules env006_install_command_matches_lockfile`
- **V2-05** SARIF 2.1.0、GitHub の注釈、Markdown、修正依頼文の各形式が同じ根拠を出し、値と絶対パスを出さない。
  - Verify: `cargo test --test cli sarif_lists_rules_and_fingerprints_findings`
  - Verify: `cargo test --test cli github_annotations_and_markdown_and_prompt`
  - Verify: `cargo test --test cli at06_values_never_reach_any_output`
- **V2-06** `--baseline` は既知の結果を終了コードから外し、新しい根拠は外さない。レポートの JSON は変えない。
  - Verify: `cargo test --test cli baseline_accepts_known_findings_but_not_new_ones`
- **V2-07** `--skip` は指定したルールをレポートから除き、未知のIDは終了コード 2。`--min-score` は充足率で終了コード 1 にする。
  - Verify: `cargo test --test cli skip_and_min_score`

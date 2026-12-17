# 受け入れ試験と自動テストの対応

初版の受け入れ試験（例A〜D と AT-01〜15）を、要件IDとして宣言し、それを確かめる自動テストに紐付ける。`cargo test --locked` ですべて実行される。harness-doctor 自身もこのファイルを SPC-001〜004 の入力として読む。

## 例示シナリオ

- **EX-1** 反復上限はあるが引き継ぎ先がない（例A）。`--only loop` で LOP-001/002 は pass、003 は fail、004 は na。score 66、coverage 100。JSON は tests/expected/loop-missing-escalation.json と一致する。
  - Verify: `cargo test --test contract example_a`
- **EX-2** CIにテストがあるが失敗を許容している（例B）。VER-004 だけが fail で終了コード 1。ジョブ側の指定や引用符なしの `on` でも同じ結果になる。
  - Verify: `cargo test --test contract example_b`
- **EX-3** 空ディレクトリ（例C）。fail 4件、unknown 1件、na 25件。score 0、coverage 80。
  - Verify: `cargo test --test contract example_c`
- **EX-4** 仕様の重複と検証漏れ（例D）。SPC-003 は2行目と4行目、SPC-004 は4行目を根拠に fail。
  - Verify: `cargo test --test contract example_d_duplicate_ids_and_missing_binding`

## 追加の必須試験

- **AT-01** 30ルールの登録表。IDに重複がなく、領域別の件数は 5、4、4、5、4、4、4。各ルールに成立・不成立のテストがある。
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

- **QA-1** 同梱の examples/ready は30ルールすべてを満たす。
  - Verify: `cargo test --test contract bundled_ready_example_passes_all_30_rules`
- **QA-2** fail と unknown には必ず具体的な改善案があり、pass と na には改善案がない。
  - Verify: `cargo test --test contract every_fail_and_unknown_explains_how_to_fix`
- **QA-3** シンボリックリンク、権限不足、深さや件数の上限で読めない入力は、存在しないではなく unknown になる。
  - Verify: `cargo test --test rules symlinked_inputs_are_unknown_not_missing`
  - Verify: `cargo test --test rules candidate_limit_is_reported`

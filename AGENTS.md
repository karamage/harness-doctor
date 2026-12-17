# harness-doctor 開発ガイド

AI エージェントと人の開発者の両方に向けた、このリポジトリで作業するための手順と約束事。利用者向けの説明は @README.md にあり、ルールの判定条件は @docs/rules.md にある。

## セットアップと確認コマンド

```sh
cargo build --locked
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

変更したら最後の 3 つを通してから PR を出す。依存を取得したあとはネットワークなしで完結する。

## 構成

処理は一方向に流れる。前の段の型だけを使い、後ろの段を呼ばない。

| 段 | 場所 | 役割 |
|---|---|---|
| CLI | `src/main.rs` | 引数、stdout と stderr、終了コード。panic は終了コード 2 に変換する |
| 列挙と読み取り | `src/scan.rs` | ファイルシステムに触れる唯一の場所。リンクを追わず、上限を守り、読めない理由を `Reason` で残す |
| 事実 | `src/facts/` | Markdown、YAML、JSON、TOML を解析し、「未設定」「不正」「未対応」「読めない」を区別した型にする |
| ルール | `src/rules/` | `Facts` を受け取り `Outcome` を返す純粋関数。登録表は `src/rules/mod.rs` の `RULES` |
| 集計 | `src/report.rs` | 結果の並び順、根拠の整列、スコアと coverage |
| 表示 | `src/render/` | human、JSON、Markdown、SARIF、GitHub の注釈、修正依頼文 |

## 守ること

- 診断中にネットワーク、子プロセス、書き込みを使わない。テストでも外部コマンドを起動するのは `harness` バイナリ自身だけにする
- ルール関数からファイルシステムを触らない。必要な情報は `src/facts/` に足す
- 出力にファイル本文、コマンド全文、設定値、参照文字列、絶対パス、パーサーのエラー文を入れない。根拠はルート相対パス、行番号、規定のフィールド位置だけにする
- 読めない入力を「存在しない」と扱わない。必ず `Reason` を付けて unknown の根拠にする
- fail と unknown には改善案を付け、pass と na には付けない。`Outcome` のコンストラクタを使えば守られる
- JSON のキー、型、列挙値、並び順は `harness-doctor/v1` の契約。変えるならスキーマのメジャー版を上げる
- ルール ID を別の意味に再利用しない

## ルールを直す・足すとき

1. `docs/rules.md`（と `docs/rules.en.md`）の該当する節を先に直し、判定条件と na・unknown の条件を決める。`harness explain` はこの表の行と段落をそのまま表示する
2. 必要な事実を `src/facts/` に足す。「すべて」なのか「いずれか」なのかを決め、読めない対象をどちらに倒すかを書く
3. `src/rules/<領域>.rs` に判定を書く。新しいルールなら `RULES` に登録する
4. `tests/rules.rs` に成立と不成立の両方のテストを足す。受け入れ試験に関わるなら `specs/acceptance.md` に ID と `Verify:` を足す

## テストの置き場所

| ファイル | 内容 |
|---|---|
| `tests/contract.rs` | 受け入れ例 A〜D、JSON v1 の契約、決定性 |
| `tests/cli.rs` | 終了コード、stdout と stderr、出力形式、`--baseline`・`--skip`、プライバシー、何も実行しないこと |
| `tests/rules.rs` | 全ルールそれぞれの成立と不成立、読み取りの上限とリンク |
| `tests/fixtures/` | 受け入れ例 A〜D の入力をそのまま置いたディレクトリ。記載したファイル以外を足さない |
| `examples/ready/` | 全ルールを満たす見本。ルールを変えたらここも満点を保つ |

一時ディレクトリは `tests/common/mod.rs` の `Repo` で作る。追加のクレートは使っていない。

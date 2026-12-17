# Changelog

## 0.1.0

初版。

- `harness doctor` による 7 領域・30 ルールの静的診断
- 日本語のターミナル表示（`--verbose` で全ルールと全根拠）と JSON v1（`harness-doctor/v1`）
- `--only`、`--fail-on`、`--require-complete` による終了コードの制御
- 読み取り専用、ネットワーク・子プロセス・書き込みなし、シンボリックリンクを追わない読み取り
- 30 ルールすべてを満たす見本 `examples/ready`

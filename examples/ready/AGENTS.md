# Agent guide

このリポジトリは CSV エクスポート用の小さな CLI です。

## Setup

```sh
npm ci
```

## Rules

- 変更したら `npm test` を通してから PR を出す。
- 設計の背景は @docs/architecture.md を読む。モジュールの境界は [architecture.md](docs/architecture.md#modules) の表に従う。
- 要件は specs/ に ID つきで書き、テストと紐付ける。

---
worker: sh scripts/worker.sh
max_iterations: 5
stuck_threshold: 2
---
# CSV export

- **CSV-001** 1,000件までは同期で出力する。
  - Verify: `npm test -- --test-name-pattern=sync`
- **CSV-002** 1,001件以上はキューに入れる。
  - 検証: test/queue.test.js

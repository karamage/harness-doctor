---
loop_frames:
  - max_iterations: 3
    exit_condition: npm test が成功する
    escalation_target: テックリードに失敗ログと差分を渡す
    progress_file: .harness/progress/fix.md
---
# Fix failing tests

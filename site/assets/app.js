(function () {
  const lang = document.documentElement.lang === "ja" ? "ja" : "en";

  const RULES = [
    // context
    { id: "CTX-001", area: "context", sev: "warning",
      en: { title: "Instruction file exists", pass: "At least one of AGENTS.md or CLAUDE.md has a non-empty body.", na: "None (missing both fails)", unknown: "File unreadable or unclosed front matter" },
      ja: { title: "指示書の本文が存在する", pass: "AGENTS.md か CLAUDE.md の少なくとも一方に非空の本文がある。", na: "なし（両方なければ fail）", unknown: "読めない、または front matter が閉じていない" } },
    { id: "CTX-002", area: "context", sev: "critical",
      en: { title: "Valid @path.md references", pass: "Every @docs/foo.md reference outside code fences resolves to a regular file inside the repo root.", na: "No @path.md references", unknown: "Target path traverses a symlink" },
      ja: { title: "@参照先が実在する", pass: "コードフェンス外の @docs/foo.md 参照がすべてルート内の通常ファイルを指す。", na: "参照がない", unknown: "参照先がシンボリックリンクを経由する" } },
    { id: "CTX-003", area: "context", sev: "warning",
      en: { title: "Valid SKILL.md front matter", pass: "Every SKILL.md declares non-empty string name and description in YAML front matter.", na: "No skills present", unknown: "SKILL.md unreadable" },
      ja: { title: "SKILL.md の必須メタデータ", pass: "すべての SKILL.md の front matter に非空の name と description がある。", na: "Skills がない", unknown: "SKILL.md が読めない" } },
    { id: "CTX-004", area: "context", sev: "warning",
      en: { title: "Unique skill names", pass: "Trimmed skill names are unique across .claude/skills and .agents/skills.", na: "Fewer than 2 skills", unknown: "Any skill name unreadable" },
      ja: { title: "Skill 名の重複なし", pass: "Skill の name（trim 後）が重複しない。", na: "Skill が2件未満", unknown: "名前を読めない Skill がある" } },
    { id: "CTX-005", area: "context", sev: "info",
      en: { title: "No duplicated instruction files", pass: "AGENTS.md and CLAUDE.md are not substantively identical copies.", na: "Either file absent or empty", unknown: "Instruction file unreadable" },
      ja: { title: "指示書の二重管理を回避", pass: "AGENTS.md と CLAUDE.md が実質同一の複製ではない。", na: "片方がない、または空", unknown: "指示書が読めない" } },
    { id: "CTX-006", area: "context", sev: "warning",
      en: { title: "Claude Code loads AGENTS.md", pass: "CLAUDE.md imports @AGENTS.md outside backticks (or is a symlink/copy of it). Claude Code skips AGENTS.md when CLAUDE.md exists.", na: "Only one of the two files exists", unknown: "CLAUDE.md unreadable or unclosed front matter" },
      ja: { title: "Claude Code が AGENTS.md を読む", pass: "CLAUDE.md がバッククォート外の @AGENTS.md で読み込む（またはリンク・複製）。CLAUDE.md があると Claude Code は AGENTS.md を自動では読まない。", na: "片方しかない", unknown: "CLAUDE.md が読めない、front matter が閉じていない" } },
    { id: "CTX-007", area: "context", sev: "warning",
      en: { title: "Instruction files within 32 KiB", pass: "Every instruction file is at most 32,768 bytes — Codex CLI's default project_doc_max_bytes.", na: "No instruction files", unknown: "Unreadable for a reason other than size" },
      ja: { title: "指示書が 32 KiB 以内", pass: "すべての指示書が 32,768 バイト以内（Codex CLI の既定の読み込み上限）。", na: "指示書がない", unknown: "サイズ以外の理由で読めない" } },
    { id: "CTX-008", area: "context", sev: "warning",
      en: { title: "No broken relative links", pass: "Relative Markdown links and images in instruction files and SKILL.md resolve to existing files or directories.", na: "No relative links", unknown: "Target is a symlink, outside the root, or encoded" },
      ja: { title: "相対リンク切れなし", pass: "指示書と SKILL.md の相対リンクと画像がすべて実在するファイルかディレクトリを指す。", na: "相対リンクがない", unknown: "リンク先がシンボリックリンク、ルート外、エンコード済み" } },
    { id: "CTX-009", area: "context", sev: "warning",
      en: { title: "Valid path-scoped rule files", pass: ".claude/rules, .cursor/rules (.mdc) and .github/instructions have closed front matter and correctly typed paths / applyTo / alwaysApply.", na: "No rule files", unknown: "Rule file unreadable" },
      ja: { title: "ルールファイルの書式", pass: ".claude/rules・.cursor/rules・.github/instructions の front matter が閉じ、paths・applyTo・alwaysApply の型が正しい。", na: "ルールファイルがない", unknown: "ルールファイルが読めない" } },
    { id: "CTX-010", area: "context", sev: "warning",
      en: { title: "Verification command documented", pass: "An instruction file names a test, lint or check command (npm test, cargo test, pytest, make check, pre-commit run …).", na: "No instruction files", unknown: "Instruction files unreadable" },
      ja: { title: "検証コマンドの記載", pass: "指示書にテスト・リント・検証のコマンド（npm test、cargo test、pytest、make check、pre-commit run など）がある。", na: "指示書がない", unknown: "指示書が読めない" } },

    // environment
    { id: "ENV-001", area: "environment", sev: "warning",
      en: { title: "Valid root manifests", pass: "All present root package.json (JSON object) and Cargo.toml (TOML) parse cleanly.", na: "None", unknown: "Neither manifest exists (unsupported stack) or unreadable" },
      ja: { title: "ルートマニフェストの構文", pass: "ルートの package.json と Cargo.toml のうち存在するものが正しく読める。", na: "なし", unknown: "両方ない（未対応技術の可能性）、または読めない" } },
    { id: "ENV-002", area: "environment", sev: "warning",
      en: { title: "Lockfile present", pass: "Node.js has a lockfile (npm/pnpm/yarn/bun); Rust has Cargo.lock.", na: "Neither language detected", unknown: "Lockfile is a symlink" },
      ja: { title: "ロックファイルの存在", pass: "Node.js には各実行系のロックファイル、Rust には Cargo.lock がある。", na: "対応言語がない", unknown: "ロックファイルがシンボリックリンク" } },
    { id: "ENV-003", area: "environment", sev: "warning",
      en: { title: "Single package manager", pass: "Node.js lockfiles belong to one manager family and match packageManager if declared.", na: "No Node.js or no lockfile", unknown: "Unsupported packageManager value" },
      ja: { title: "パッケージマネージャの一貫性", pass: "Node.js のロックファイルが1系統にそろい、packageManager と一致する。", na: "Node.js またはロックファイルがない", unknown: "npm/pnpm/yarn/bun 以外の指定" } },
    { id: "ENV-004", area: "environment", sev: "info",
      en: { title: "Setup command documented", pass: "README.md, README.ja.md, or instruction files contain a setup command per detected language.", na: "No supported language", unknown: "Docs unreadable" },
      ja: { title: "セットアップ手順の記載", pass: "README（EN/JA）か指示書に検出した各言語のセットアップ行がある。", na: "対応言語がない", unknown: "文書が読めない" } },
    { id: "ENV-005", area: "environment", sev: "warning",
      en: { title: "Documented scripts exist", pass: "Every npm/pnpm/yarn/bun run <script> and make <target> in instruction files is defined at the root.", na: "No such commands, or no root package.json / Makefile", unknown: "Manifest unreadable or Makefile targets undecidable" },
      ja: { title: "指示書のスクリプト参照", pass: "指示書の <npm|pnpm|yarn|bun> run <名前> と make <ターゲット> がすべてルートに定義されている。", na: "該当コマンドがない、またはマニフェストがない", unknown: "マニフェストが読めない、Makefile のターゲットを確定できない" } },
    { id: "ENV-006", area: "environment", sev: "warning",
      en: { title: "Install command matches lockfile", pass: "Documented install commands use the package manager of the lockfile (or packageManager).", na: "No Node.js, no single package manager, or no install command", unknown: "Instruction file unreadable" },
      ja: { title: "インストール手順とロックファイル", pass: "指示書のインストールコマンドがロックファイル（または packageManager）と同じパッケージマネージャを使う。", na: "Node.js がない、実行系を特定できない、インストール手順がない", unknown: "指示書が読めない" } },
    { id: "ENV-007", area: "environment", sev: "info",
      en: { title: "Runtime version pinned", pass: "Node.js (.nvmrc, .node-version, engines.node …) and Rust (rust-toolchain.toml, rust-version …) versions are pinned in the repo.", na: "No supported language", unknown: "Version file unreadable" },
      ja: { title: "実行環境の版の固定", pass: "Node.js（.nvmrc、.node-version、engines.node など）と Rust（rust-toolchain.toml、rust-version など）の版を固定している。", na: "対応言語がない", unknown: "版の指定ファイルが読めない" } },

    // specification
    { id: "SPC-001", area: "specification", sev: "warning",
      en: { title: "Specification file exists", pass: "At least one spec file (spec.md, SPEC.md, specs/**/*.md, docs/specs/**/*.md) has a non-empty body.", na: "None", unknown: "Spec file unreadable" },
      ja: { title: "仕様ファイルの存在", pass: "仕様ファイルが1件以上あり、少なくとも1件の本文が非空。", na: "なし", unknown: "仕様ファイルが読めない" } },
    { id: "SPC-002", area: "specification", sev: "warning",
      en: { title: "Requirement IDs declared", pass: "Every non-empty spec file declares at least one - **ABC-001** requirement ID.", na: "No non-empty spec", unknown: "Spec file unreadable" },
      ja: { title: "要件 ID の宣言", pass: "本文のあるすべての仕様に - **ABC-001** 形式の要件ID宣言がある。", na: "本文のある仕様がない", unknown: "仕様ファイルが読めない" } },
    { id: "SPC-003", area: "specification", sev: "warning",
      en: { title: "Unique requirement IDs", pass: "Declared requirement IDs do not collide across the repository.", na: "No declarations", unknown: "Spec file unreadable" },
      ja: { title: "要件 ID の重複なし", pass: "要件IDの宣言がリポジトリ全体で重複しない。", na: "宣言がない", unknown: "仕様ファイルが読めない" } },
    { id: "SPC-004", area: "specification", sev: "warning",
      en: { title: "Verification bindings present", pass: "Every requirement declaration has a Verify:/Bind:/Trace: (or 検証:/照合:/追跡:) binding.", na: "No declarations", unknown: "Spec file unreadable" },
      ja: { title: "検証への紐付け", pass: "すべての要件宣言に Verify: や 検証: などの検証紐付けがある。", na: "宣言がない", unknown: "仕様ファイルが読めない" } },

    // verification
    { id: "VER-001", area: "verification", sev: "warning",
      en: { title: "Standard test entrypoint", pass: "Node.js scripts.test is a real command (not placeholder/exit 0); Rust defines [package].", na: "No supported language", unknown: "Virtual workspace only or manifest unreadable" },
      ja: { title: "標準のテスト入口", pass: "Node.js は scripts.test が実体あるコマンド、Rust は [package] がある。", na: "対応言語がない", unknown: "仮想ワークスペースのみ、または読めない" } },
    { id: "VER-002", area: "verification", sev: "warning",
      en: { title: "Valid GitHub Actions workflows", pass: "At least one .github/workflows/*.yml|yaml exists and all define a non-empty jobs mapping.", na: "None (absence fails)", unknown: "Workflow unreadable" },
      ja: { title: "有効な GitHub Actions", pass: "ワークフローが1件以上あり、すべて空でない jobs マッピングを持つ。", na: "なし（未検出は fail）", unknown: "ワークフローが読めない" } },
    { id: "VER-003", area: "verification", sev: "warning",
      en: { title: "CI invokes tests", pass: "At least one workflow run step calls npm/pnpm/yarn/bun test (or run test) or cargo test.", na: "No CI workflows", unknown: "Complex shell line, ${{ }} expression, reusable workflow only" },
      ja: { title: "CI でのテスト呼び出し", pass: "いずれかのワークフローの run に標準のテスト呼び出しがある。", na: "CI がない", unknown: "複雑なシェル行、式、再利用ワークフローのみ" } },
    { id: "VER-004", area: "verification", sev: "critical",
      en: { title: "Test failures not suppressed", pass: "Every detected test step and its parent job leave continue-on-error unset or false.", na: "No test invocation", unknown: "continue-on-error is an expression or string" },
      ja: { title: "テスト失敗の黙殺なし", pass: "テストステップと親ジョブの continue-on-error が未指定か false。", na: "テスト呼び出しがない", unknown: "continue-on-error が式や文字列" } },
    { id: "VER-005", area: "verification", sev: "warning",
      en: { title: "Tests run on pull_request", pass: "At least one test-invoking workflow triggers on pull_request.", na: "No test invocation", unknown: "Test invocation detection uncertain" },
      ja: { title: "pull_request での起動", pass: "テスト呼び出しのあるワークフローの少なくとも1件が pull_request で起動。", na: "テスト呼び出しがない", unknown: "テスト呼び出し検出自体が不能" } },
    { id: "VER-006", area: "verification", sev: "critical",
      en: { title: "Test failures not swallowed", pass: "No test line ends in || true, || :, || exit 0, or a pipe (| tee log) under a shell without pipefail.", na: "No test invocation", unknown: "Shell for the pipe cannot be determined" },
      ja: { title: "テスト失敗の握りつぶしなし", pass: "テストの行が || true・|| :・|| exit 0 や、pipefail のないシェルでのパイプ（| tee log）で終わらない。", na: "テスト呼び出しがない", unknown: "パイプを実行するシェルを特定できない" } },

    // guardrails
    { id: "GRD-001", area: "guardrails", sev: "warning",
      en: { title: "Valid .claude/settings.json", pass: ".claude/settings.json is a JSON object with object-typed hooks and permissions if present.", na: "Settings file absent", unknown: "Settings file unreadable" },
      ja: { title: ".claude/settings.json の構文", pass: "JSON オブジェクトであり、hooks と permissions があればオブジェクト。", na: "設定ファイルがない", unknown: "設定ファイルが読めない" } },
    { id: "GRD-002", area: "guardrails", sev: "critical",
      en: { title: "Hook scripts exist locally", pass: "Every local script statically referenced by type: command hooks exists as a regular file.", na: "No settings or script hooks", unknown: "Path uses variables/quotes/absolute path or escapes root" },
      ja: { title: "フックのスクリプトが実在", pass: "type: command が静的に参照するローカルスクリプトがすべて通常ファイル。", na: "設定やスクリプトフックがない", unknown: "変数・引用符・絶対パスを含む、または構造不正" } },
    { id: "GRD-003", area: "guardrails", sev: "warning",
      en: { title: "No wildcard permissions.allow", pass: "permissions.allow contains no trimmed entry equal to *, Bash, or Bash(*).", na: "permissions.allow absent", unknown: "allow is not an array" },
      ja: { title: "広すぎる権限許可なし", pass: "permissions.allow に *、Bash、Bash(*) が含まれない。", na: "permissions.allow がない", unknown: "allow が配列でない" } },
    { id: "GRD-004", area: "guardrails", sev: "info",
      en: { title: "CODEOWNERS defined", pass: "First matching CODEOWNERS (.github/, root, docs/) has a non-comment line with 2+ tokens.", na: "None (absence fails)", unknown: "CODEOWNERS unreadable" },
      ja: { title: "CODEOWNERS の指定", pass: "最初に見つかった CODEOWNERS に空行・コメント以外で2トークン以上の行がある。", na: "なし（未検出は fail）", unknown: "CODEOWNERS が読めない" } },
    { id: "GRD-005", area: "guardrails", sev: "warning",
      en: { title: "No bypassed permissions or sandbox", pass: "Shared settings avoid defaultMode bypassPermissions, --dangerously-skip-permissions hooks and Codex sandbox_mode danger-full-access.", na: "No .claude/settings.json or .codex/config.toml", unknown: "Settings unreadable or invalid" },
      ja: { title: "権限確認とサンドボックスの無効化なし", pass: "共有設定に bypassPermissions、--dangerously-skip-permissions、Codex の danger-full-access がない。", na: "設定ファイルがない", unknown: "設定ファイルが読めない、構文不正" } },
    { id: "GRD-006", area: "guardrails", sev: "critical",
      en: { title: "No plain-text secrets", pass: "Instructions, agent and MCP settings, Skills, rule files and CI contain no token in a known format (values are never printed).", na: "No harness inputs", unknown: "Input unreadable" },
      ja: { title: "平文のシークレットなし", pass: "指示書・エージェントと MCP の設定・Skills・ルールファイル・CI に既知の形式のトークンがない（値は表示しない）。", na: "検査する入力がない", unknown: "入力が読めない" } },
    { id: "GRD-007", area: "guardrails", sev: "warning",
      en: { title: "MCP server hygiene", pass: "Every MCP server has a transport and no plain-HTTP remote, deprecated SSE, archived reference server or misplaced .claude/mcp.json.", na: "No MCP configuration", unknown: "Configuration unreadable" },
      ja: { title: "MCP サーバーの定義", pass: "各 MCP サーバーに接続方法があり、平文 HTTP・非推奨の SSE・アーカイブ済みサーバー・誤った置き場所がない。", na: "MCP の設定がない", unknown: "設定ファイルが読めない" } },
    { id: "GRD-008", area: "guardrails", sev: "info",
      en: { title: "CODEOWNERS protect the harness", pass: "CODEOWNERS assigns owners to every CI workflow, instruction file and .claude/settings.json.", na: "No CODEOWNERS, or nothing to protect", unknown: "CODEOWNERS unreadable" },
      ja: { title: "検証基盤のコードオーナー", pass: "CODEOWNERS が CI ワークフロー・指示書・.claude/settings.json のすべてに担当者を割り当てている。", na: "CODEOWNERS がない、守る対象がない", unknown: "CODEOWNERS が読めない" } },

    // loop
    { id: "LOP-001", area: "loop", sev: "critical",
      en: { title: "Explicit max_iterations cap", pass: "Every loop frame and worker spec explicitly declares a positive integer max_iterations.", na: "No loop/worker declarations", unknown: "Malformed front matter" },
      ja: { title: "反復上限 max_iterations の明示", pass: "すべてのフレームとワーカーに正の整数の max_iterations が明示されている。", na: "反復・ワーカー宣言がない", unknown: "front matter が不正" } },
    { id: "LOP-002", area: "loop", sev: "warning",
      en: { title: "Explicit exit_condition", pass: "Every loop frame declares a non-empty exit_condition.", na: "No loop frames", unknown: "Malformed front matter" },
      ja: { title: "終了条件 exit_condition", pass: "すべてのフレームに非空の exit_condition がある。", na: "フレームがない", unknown: "front matter が不正" } },
    { id: "LOP-003", area: "loop", sev: "warning",
      en: { title: "Human escalation_target", pass: "Every loop frame declares a non-empty escalation_target.", na: "No loop frames", unknown: "Malformed front matter" },
      ja: { title: "人への引き継ぎ先 escalation_target", pass: "すべてのフレームに非空の escalation_target がある。", na: "フレームがない", unknown: "front matter が不正" } },
    { id: "LOP-004", area: "loop", sev: "warning",
      en: { title: "Bounded stuck_threshold", pass: "Every worker's stuck_threshold is a positive integer <= max_iterations.", na: "No workers declared", unknown: "max_iterations invalid so comparison impossible" },
      ja: { title: "停滞検知 stuck_threshold", pass: "すべてのワーカーの stuck_threshold が正の整数で max_iterations 以下。", na: "ワーカーがない", unknown: "max_iterations が比較不能" } },

    // observability
    { id: "OBS-001", area: "observability", sev: "info",
      en: { title: "Loop progress_file declared", pass: "Every loop frame declares a non-empty progress_file.", na: "No loop frames", unknown: "Malformed front matter" },
      ja: { title: "進捗ファイル progress_file", pass: "すべてのフレームに非空の progress_file がある。", na: "フレームがない", unknown: "front matter が不正" } },
    { id: "OBS-002", area: "observability", sev: "info",
      en: { title: "CI uploads test artifacts", pass: "A test-invoking workflow includes actions/upload-artifact@* with non-empty with.path.", na: "No test invocation", unknown: "Test invocation detection uncertain" },
      ja: { title: "CI の artifact 保存", pass: "テスト含むワークフローに actions/upload-artifact@ と非空 with.path がある。", na: "テスト呼び出しがない", unknown: "テスト呼び出し検出不能" } },
    { id: "OBS-003", area: "observability", sev: "info",
      en: { title: "CI writes Job Summary", pass: "A test-invoking workflow writes to $GITHUB_STEP_SUMMARY or ${GITHUB_STEP_SUMMARY}.", na: "No test invocation", unknown: "Test invocation detection uncertain" },
      ja: { title: "ジョブサマリー出力", pass: "テスト含むワークフローが $GITHUB_STEP_SUMMARY へ書き出している。", na: "テスト呼び出しがない", unknown: "テスト呼び出し検出不能" } },
    { id: "OBS-004", area: "observability", sev: "info",
      en: { title: "Named test steps", pass: "Every test-invoking step has a non-empty name or id.", na: "No test invocation", unknown: "Test invocation detection uncertain" },
      ja: { title: "テストステップの名前付け", pass: "テストを呼ぶすべてのステップに非空の name または id がある。", na: "テスト呼び出しがない", unknown: "テスト呼び出し検出不能" } }
  ];

  const SCENARIOS = {
    ver004: {
      cmd: "$ harness doctor ./my-app --only verification",
      badges: [
        { cls: "b-critical", text: "exit 1 · 1 critical" },
        { cls: "b-pass", text: "score 83/100" },
        { cls: "b-info", text: "coverage 100%" }
      ],
      note: {
        en: "Reports both facts: tests are invoked (VER-003 pass) AND failures are suppressed by continue-on-error: true (VER-004 critical fail).",
        ja: "テスト呼び出しがある事実（VER-003 pass）と、continue-on-error: true で失敗が無視される事実（VER-004 critical fail）の両方を返します。"
      },
      human: `Harness Doctor 0.2.0   静的診断 / verification
重大な指摘 1件（VER-004）   確認不能 0件
verification   充足率 83/100   判定率 100%   pass 5 / fail 1 / unknown 0 / na 0

■ 指摘 (fail) 1件

[critical] VER-004  テストのステップまたはその親ジョブが continue-on-error: true で、テストが失敗してもCIが成功扱いになります
  .github/workflows/check.yml:9  jobs.check.steps[0].continue-on-error
  改善案  根拠の continue-on-error: true を削除するか false にし、テストが失敗したらCIが失敗するようにしてください。不安定なテストは別のジョブに隔離して直してください。

充足率は静的チェックの充足率です。テストの成否、品質保証、自律運転の許可を意味しません。`,
      json: `{
  "schema": "harness-doctor/v1",
  "version": "0.2.0",
  "mode": "static",
  "scope": ["verification"],
  "autonomy_level": null,
  "summary": { "pass": 5, "fail": 1, "unknown": 0, "na": 0, "critical_failures": 1, "score": 83, "coverage": 100 },
  "results": [
    {
      "id": "VER-004",
      "category": "verification",
      "severity": "critical",
      "status": "fail",
      "evidence": [{ "path": ".github/workflows/check.yml", "line": 9, "field": "jobs.check.steps[0].continue-on-error" }]
    }
  ]
}`
    },
    lop003: {
      cmd: "$ harness doctor tests/fixtures/loop-missing-escalation --only loop",
      badges: [
        { cls: "b-warning", text: "exit 0 (exit 1 with --fail-on warning)" },
        { cls: "b-pass", text: "score 66/100" },
        { cls: "b-info", text: "coverage 100%" }
      ],
      note: {
        en: "Loop frame sets max_iterations and exit_condition (pass), omits escalation_target (warning fail), and has no worker (LOP-004 na).",
        ja: "max_iterations と exit_condition は充足、escalation_target が未記載（warning fail）、worker 宣言なし（LOP-004 na）の例です。"
      },
      human: `Harness Doctor 0.2.0   静的診断 / loop
重大な指摘 0件   確認不能 0件
loop           充足率 66/100   判定率 100%   pass 2 / fail 1 / unknown 0 / na 1

■ 指摘 (fail) 1件

[warning] LOP-003  人への引き継ぎ先が未記載です。
  .harness/workflows/fix.md  loop_frames[0].escalation_target
  改善案  上限到達時に誰へ何を渡すかを記述してください。`,
      json: `{
  "schema": "harness-doctor/v1",
  "version": "0.2.0",
  "mode": "static",
  "scope": ["loop"],
  "autonomy_level": null,
  "summary": { "pass": 2, "fail": 1, "unknown": 0, "na": 1, "critical_failures": 0, "score": 66, "coverage": 100 },
  "categories": { "loop": { "pass": 2, "fail": 1, "unknown": 0, "na": 1, "critical_failures": 0, "score": 66, "coverage": 100 } },
  "results": [
    {
      "id": "LOP-003", "category": "loop", "severity": "warning", "status": "fail",
      "title": "人への引き継ぎ先", "message": "人への引き継ぎ先が未記載です。",
      "evidence": [{ "path": ".harness/workflows/fix.md", "line": null, "field": "loop_frames[0].escalation_target" }],
      "remediation": "上限到達時に誰へ何を渡すかを記述してください。"
    }
  ]
}`
    },
    empty: {
      cmd: "$ harness doctor ./empty-dir --require-complete",
      badges: [
        { cls: "b-unknown", text: "exit 1 · 1 unknown (ENV-001)" },
        { cls: "b-warning", text: "4 fail · 38 na" },
        { cls: "b-info", text: "coverage 80%" }
      ],
      note: {
        en: "Never pretends an unsupported stack is missing: ENV-001 reports unknown with a reason instead of failing falsely.",
        ja: "未対応言語の可能性がある空ディレクトリでは、ENV-001 を勝手に fail にせず理由つきの unknown として返します。"
      },
      human: `Harness Doctor 0.2.0   静的診断 / 全7領域・43ルール
重大な指摘 0件   確認不能 1件（ENV-001）
全体            充足率 0/100   判定率 80%   pass 0 / fail 4 / unknown 1 / na 38

■ 指摘 (fail) 4件
[warning] CTX-001  AGENTS.md / CLAUDE.md が見つかりません
[warning] SPC-001  仕様ファイルが見つかりません
[warning] VER-002  GitHub Actions のワークフローが見つかりません
[info]    GRD-004  CODEOWNERS が見つかりません

■ 確認不能 (unknown) 1件
[warning] ENV-001  package.json と Cargo.toml のどちらもありません（未対応の技術の可能性があります）`,
      json: `{
  "schema": "harness-doctor/v1",
  "version": "0.2.0",
  "mode": "static",
  "scope": ["context","environment","specification","verification","guardrails","loop","observability"],
  "autonomy_level": null,
  "summary": { "pass": 0, "fail": 4, "unknown": 1, "na": 38, "critical_failures": 0, "score": 0, "coverage": 80 }
}`
    },
    ready: {
      cmd: "$ harness doctor examples/ready --fail-on warning --require-complete",
      badges: [
        { cls: "b-pass", text: "exit 0 · 43/43 pass" },
        { cls: "b-pass", text: "score 100/100" },
        { cls: "b-info", text: "coverage 100%" }
      ],
      note: {
        en: "Bundled examples/ready passes every single one of the 43 rules across all 7 harness areas — copy its patterns into your own repo.",
        ja: "同梱の examples/ready は全7領域・43ルールすべてを pass します。各設定ファイルの書き方の見本としてそのまま参照できます。"
      },
      human: `Harness Doctor 0.2.0   静的診断 / 全7領域・43ルール
重大な指摘 0件   確認不能 0件
全体            充足率 100/100   判定率 100%   pass 43 / fail 0 / unknown 0 / na 0
context         充足率 100/100   判定率 100%   pass 10 / fail 0 / unknown 0 / na 0
environment     充足率 100/100   判定率 100%   pass 7 / fail 0 / unknown 0 / na 0
specification   充足率 100/100   判定率 100%   pass 4 / fail 0 / unknown 0 / na 0
verification    充足率 100/100   判定率 100%   pass 6 / fail 0 / unknown 0 / na 0
guardrails      充足率 100/100   判定率 100%   pass 8 / fail 0 / unknown 0 / na 0
loop            充足率 100/100   判定率 100%   pass 4 / fail 0 / unknown 0 / na 0
observability   充足率 100/100   判定率 100%   pass 4 / fail 0 / unknown 0 / na 0

指摘と確認不能な項目はありません。`,
      json: `{
  "schema": "harness-doctor/v1",
  "version": "0.2.0",
  "mode": "static",
  "scope": ["context","environment","specification","verification","guardrails","loop","observability"],
  "autonomy_level": null,
  "summary": { "pass": 43, "fail": 0, "unknown": 0, "na": 0, "critical_failures": 0, "score": 100, "coverage": 100 }
}`
    }
  };

  // Interactive demo controller
  let activeScenario = "ver004";
  let activeMode = "human";

  function renderDemo() {
    const sc = SCENARIOS[activeScenario];
    if (!sc) return;
    const cmdEl = document.getElementById("demo-cmd");
    const badgesEl = document.getElementById("demo-badges");
    const bodyEl = document.getElementById("demo-body");
    const noteEl = document.getElementById("demo-note");
    if (!cmdEl || !bodyEl) return;

    cmdEl.textContent = activeMode === "json" ? sc.cmd + " --format json" : sc.cmd;
    badgesEl.innerHTML = sc.badges
      .map((b) => `<span class="badge ${b.cls}">${b.text}</span>`)
      .join("");
    bodyEl.textContent = sc[activeMode];
    noteEl.textContent = sc.note[lang];
  }

  document.querySelectorAll(".demo-tab").forEach((btn) => {
    btn.addEventListener("click", () => {
      activeScenario = btn.dataset.scenario;
      document.querySelectorAll(".demo-tab").forEach((b) => b.classList.toggle("active", b === btn));
      renderDemo();
    });
  });

  document.querySelectorAll(".mode-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      activeMode = btn.dataset.mode;
      document.querySelectorAll(".mode-btn").forEach((b) => b.classList.toggle("active", b === btn));
      renderDemo();
    });
  });

  renderDemo();

  // Rule explorer controller
  let areaFilter = "all";
  let sevFilter = "all";
  let query = "";

  const rulesGrid = document.getElementById("rules-grid");
  const ruleCount = document.getElementById("rule-count");
  const searchInput = document.getElementById("rule-search");

  function renderRules() {
    if (!rulesGrid) return;
    const q = query.trim().toLowerCase();
    const filtered = RULES.filter((r) => {
      if (areaFilter !== "all" && r.area !== areaFilter) return false;
      if (sevFilter !== "all" && r.sev !== sevFilter) return false;
      if (!q) return true;
      const t = r[lang];
      const hay = `${r.id} ${r.area} ${r.sev} ${t.title} ${t.pass} ${t.na} ${t.unknown}`.toLowerCase();
      return hay.includes(q);
    });

    if (ruleCount) {
      ruleCount.textContent = lang === "ja"
        ? `${filtered.length} / ${RULES.length} ルールを表示中`
        : `Showing ${filtered.length} of ${RULES.length} rules`;
    }

    const naLabel = lang === "ja" ? "対象外 (na)" : "na";
    const unkLabel = lang === "ja" ? "確認不能 (unknown)" : "unknown";

    rulesGrid.innerHTML = filtered
      .map((r) => {
        const t = r[lang];
        const sevCls = r.sev === "critical" ? "b-critical" : r.sev === "warning" ? "b-warning" : "b-info";
        return `<article class="rule-card ${r.sev === "critical" ? "is-critical" : ""}">
          <div class="rule-head">
            <span class="rule-id">${r.id}</span>
            <div style="display:flex;gap:6px;align-items:center;">
              <span class="rule-area">${r.area}</span>
              <span class="badge ${sevCls}">${r.sev}</span>
            </div>
          </div>
          <div class="rule-title">${t.title}</div>
          <div class="rule-pass">${t.pass}</div>
          <div class="rule-meta">
            <div><strong>${naLabel}:</strong> ${t.na}</div>
            <div><strong>${unkLabel}:</strong> ${t.unknown}</div>
          </div>
        </article>`;
      })
      .join("");
  }

  document.querySelectorAll("[data-area]").forEach((btn) => {
    btn.addEventListener("click", () => {
      areaFilter = btn.dataset.area;
      document.querySelectorAll("[data-area]").forEach((b) => b.classList.toggle("active", b === btn));
      renderRules();
    });
  });

  document.querySelectorAll("[data-sev]").forEach((btn) => {
    btn.addEventListener("click", () => {
      sevFilter = btn.dataset.sev;
      document.querySelectorAll("[data-sev]").forEach((b) => b.classList.toggle("active", b === btn));
      renderRules();
    });
  });

  if (searchInput) {
    searchInput.addEventListener("input", (e) => {
      query = e.target.value;
      renderRules();
    });
  }

  renderRules();

  // Copy buttons
  document.querySelectorAll("[data-copy]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const targetId = btn.dataset.copy;
      const text = targetId ? document.getElementById(targetId)?.textContent?.trim() : btn.dataset.copyText;
      if (!text) return;
      try {
        await navigator.clipboard.writeText(text);
        const orig = btn.textContent;
        btn.textContent = lang === "ja" ? "コピー済み" : "Copied";
        btn.classList.add("copied");
        setTimeout(() => {
          btn.textContent = orig;
          btn.classList.remove("copied");
        }, 1600);
      } catch (_) {}
    });
  });
})();

//! `harness` — command line entry point. Argument handling, stdout/stderr and exit codes.

use clap::{ArgAction, Args, Parser, Subcommand, ValueEnum};
use harness_doctor::render::{self, HumanOptions};
use harness_doctor::{diagnose, exit_code_with_baseline, explain, rules, Baseline, Category, FailOn, Options};
use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "harness",
    version,
    about = "AIに開発を任せる前に、リポジトリの整えるべき箇所を静的に診断します",
    disable_help_subcommand = true,
    disable_help_flag = true,
    disable_version_flag = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,

    /// ヘルプを表示する
    #[arg(short, long, action = ArgAction::Help, global = true)]
    help: Option<bool>,

    /// バージョンを表示する
    #[arg(short = 'V', long, action = ArgAction::Version)]
    version: Option<bool>,
}

#[derive(Subcommand)]
enum Command {
    /// リポジトリを読み取り専用で診断し、根拠と改善案を表示する
    #[command(
        long_about = "リポジトリを読み取り専用で診断し、7領域・43ルールの結果を根拠と改善案つきで表示します。\nネットワーク通信・外部コマンドの実行・ファイルの書き込みは一切行いません。",
        after_help = "終了コード:\n  0  判定条件に抵触しなかった\n  1  --fail-on の対象となる fail がある、--require-complete で unknown がある、または充足率が --min-score 未満\n  2  引数エラー、またはルートを開けないなど診断自体を完了できなかった\n\n例:\n  harness doctor\n  harness doctor ./my-app --only verification --verbose\n  harness doctor . --format json --fail-on warning --require-complete > doctor.json\n  harness doctor . --format sarif > harness.sarif\n  harness doctor . --format prompt | pbcopy\n  harness doctor . --baseline doctor.json --fail-on warning"
    )]
    Doctor(DoctorArgs),
    /// 全ルールの一覧を表示する
    Rules(RulesArgs),
    /// ルールの判定条件と直し方を表示する（例: harness explain VER-006）
    Explain(ExplainArgs),
}

#[derive(Args)]
struct RulesArgs {
    /// 出力形式（human か json）
    #[arg(long, value_enum, default_value_t = ListFormat::Human)]
    format: ListFormat,
}

#[derive(Clone, Copy, ValueEnum)]
enum ListFormat {
    Human,
    Json,
}

#[derive(Args)]
struct ExplainArgs {
    /// ルールID（例: CTX-002）
    #[arg(value_name = "RULE_ID")]
    id: String,
}

#[derive(Args)]
struct DoctorArgs {
    /// 診断するディレクトリ（省略時は現在のディレクトリ。親のGitルートは探さない）
    path: Option<PathBuf>,

    /// 出力形式
    #[arg(long, value_enum, default_value_t = Format::Human)]
    format: Format,

    /// 診断する領域を1つに絞る
    #[arg(long, value_enum, value_name = "AREA")]
    only: Option<Area>,

    /// 終了コード1にする fail の重要度（never は指摘による終了1だけを抑える）
    #[arg(long, value_enum, value_name = "SEVERITY", default_value_t = FailOnArg::Critical)]
    fail_on: FailOnArg,

    /// 選択範囲に unknown が1件でもあれば終了コード1にする（--fail-on never より優先）
    #[arg(long)]
    require_complete: bool,

    /// 充足率がこの値（0〜100）未満なら終了コード1にする
    #[arg(long, value_name = "SCORE", value_parser = clap::value_parser!(u32).range(0..=100))]
    min_score: Option<u32>,

    /// 指定したルールを診断から除く（複数回、またはカンマ区切りで指定できる）
    #[arg(long, value_name = "RULE_ID", value_delimiter = ',')]
    skip: Vec<String>,

    /// 以前の JSON レポートにある fail と unknown を既知とし、終了コードに数えない
    #[arg(long, value_name = "FILE")]
    baseline: Option<PathBuf>,

    /// pass と na を含む全ルールと全根拠を表示する（JSONは常に全件）
    #[arg(long)]
    verbose: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    /// 端末向けの表示
    Human,
    /// 機械可読な harness-doctor/v1
    Json,
    /// プルリクエストのコメントやジョブサマリー向け
    Markdown,
    /// GitHub code scanning などの SARIF 2.1.0
    Sarif,
    /// GitHub Actions の注釈（::error など）
    Github,
    /// コーディングエージェントに渡す修正依頼文
    Prompt,
}

#[derive(Clone, Copy, ValueEnum)]
enum Area {
    Context,
    Environment,
    Specification,
    Verification,
    Guardrails,
    Loop,
    Observability,
}

impl From<Area> for Category {
    fn from(a: Area) -> Category {
        match a {
            Area::Context => Category::Context,
            Area::Environment => Category::Environment,
            Area::Specification => Category::Specification,
            Area::Verification => Category::Verification,
            Area::Guardrails => Category::Guardrails,
            Area::Loop => Category::Loop,
            Area::Observability => Category::Observability,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum FailOnArg {
    Critical,
    Warning,
    Never,
}

impl From<FailOnArg> for FailOn {
    fn from(f: FailOnArg) -> FailOn {
        match f {
            FailOnArg::Critical => FailOn::Critical,
            FailOnArg::Warning => FailOn::Warning,
            FailOnArg::Never => FailOn::Never,
        }
    }
}

fn main() -> ExitCode {
    // An internal error must not leak a partial report, paths or file contents.
    // Only the source location is shown: the panic message itself could carry input data.
    std::panic::set_hook(Box::new(|info| {
        let at = info.location().map(|l| format!("（{}:{}）", l.file(), l.line())).unwrap_or_default();
        eprintln!("harness: 内部エラーのため診断を完了できませんでした{at}");
        std::process::exit(2);
    }));

    let cli = Cli::parse();
    match cli.command {
        Command::Doctor(args) => doctor(args),
        Command::Rules(args) => finish(print(&match args.format {
            ListFormat::Human => explain::list(),
            ListFormat::Json => explain::list_json(),
        })),
        Command::Explain(args) => match explain::explain(&args.id.to_ascii_uppercase()) {
            Some(text) => finish(print(&text)),
            None => usage("未知のルールIDです。`harness rules` で一覧を確認できます"),
        },
    }
}

fn usage(message: &str) -> ExitCode {
    eprintln!("harness: {message}");
    ExitCode::from(2)
}

/// Write everything to stdout.
fn print(output: &str) -> bool {
    let mut stdout = std::io::stdout().lock();
    stdout.write_all(output.as_bytes()).and_then(|_| stdout.flush()).is_ok()
}

/// A closed pipe is not a diagnosis result: exit 2.
fn finish(written: bool) -> ExitCode {
    if written {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(2)
    }
}

/// The largest baseline accepted: far above any real report, small enough to read at once.
const BASELINE_LIMIT: u64 = 16 * 1024 * 1024;

/// Read a baseline report. Errors never repeat the path or the file's content.
fn load_baseline(path: &Path) -> Result<Baseline, String> {
    let file = std::fs::File::open(path).map_err(|_| "--baseline のファイルを開けません".to_string())?;
    let mut text = String::new();
    file.take(BASELINE_LIMIT + 1)
        .read_to_string(&mut text)
        .map_err(|_| "--baseline のファイルをUTF-8のテキストとして読めません".to_string())?;
    if text.len() as u64 > BASELINE_LIMIT {
        return Err("--baseline のファイルが大きすぎます（上限16 MiB）".to_string());
    }
    Baseline::parse(&text).map_err(|e| e.to_string())
}

fn doctor(args: DoctorArgs) -> ExitCode {
    let mut skip = Vec::new();
    for id in &args.skip {
        let id = id.trim().to_ascii_uppercase();
        if id.is_empty() {
            continue;
        }
        if rules::find(&id).is_none() {
            return usage("--skip に未知のルールIDがあります。`harness rules` で一覧を確認できます");
        }
        skip.push(id);
    }
    let baseline = match args.baseline.as_deref().map(load_baseline).transpose() {
        Ok(b) => b,
        Err(message) => return usage(&message),
    };

    let options = Options { scope: args.only.map(Category::from).into_iter().collect(), skip, ..Options::default() };
    let root = args.path.unwrap_or_else(|| PathBuf::from("."));
    let report = match diagnose(&root, &options) {
        Ok(report) => report,
        Err(e) => return usage(&e.to_string()),
    };

    let b = baseline.as_ref();
    let output = match args.format {
        Format::Json => render::json(&report),
        Format::Human => {
            let color = std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none();
            render::human(&report, HumanOptions { verbose: args.verbose, color })
        }
        Format::Markdown => render::markdown(&report, b),
        Format::Sarif => render::sarif(&report, b),
        Format::Github => render::github(&report, b),
        Format::Prompt => render::prompt(&report, b),
    };
    if !print(&output) {
        return ExitCode::from(2);
    }
    let mut code = exit_code_with_baseline(&report, args.fail_on.into(), args.require_complete, b);
    if let (Some(min), Some(score)) = (args.min_score, report.summary.score) {
        if score < min {
            code = 1;
        }
    }
    ExitCode::from(code as u8)
}

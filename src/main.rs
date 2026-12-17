//! `harness` — command line entry point. Argument handling, stdout/stderr and exit codes.

use clap::{ArgAction, Args, Parser, Subcommand, ValueEnum};
use harness_doctor::render::{self, HumanOptions};
use harness_doctor::{diagnose, exit_code, Category, FailOn, Options};
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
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
        long_about = "リポジトリを読み取り専用で診断し、7領域・30ルールの結果を根拠と改善案つきで表示します。\nネットワーク通信・外部コマンドの実行・ファイルの書き込みは一切行いません。",
        after_help = "終了コード:\n  0  判定条件に抵触しなかった\n  1  --fail-on の対象となる fail がある、または --require-complete で unknown がある\n  2  引数エラー、またはルートを開けないなど診断自体を完了できなかった\n\n例:\n  harness doctor\n  harness doctor ./my-app --only verification --verbose\n  harness doctor . --format json --fail-on warning --require-complete > doctor.json"
    )]
    Doctor(DoctorArgs),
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

    /// pass と na を含む全ルールと全根拠を表示する（JSONは常に全件）
    #[arg(long)]
    verbose: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Human,
    Json,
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
    let Command::Doctor(args) = cli.command;

    let options = Options { scope: args.only.map(Category::from).into_iter().collect(), ..Options::default() };
    let root = args.path.unwrap_or_else(|| PathBuf::from("."));
    let report = match diagnose(&root, &options) {
        Ok(report) => report,
        Err(e) => {
            eprintln!("harness: {e}");
            return ExitCode::from(2);
        }
    };

    let output = match args.format {
        Format::Json => render::json(&report),
        Format::Human => {
            let color = std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none();
            render::human(&report, HumanOptions { verbose: args.verbose, color })
        }
    };
    let mut stdout = std::io::stdout().lock();
    if stdout.write_all(output.as_bytes()).and_then(|_| stdout.flush()).is_err() {
        // A closed pipe is not a diagnosis result; keep the exit code meaningful.
        return ExitCode::from(2);
    }
    ExitCode::from(exit_code(&report, args.fail_on.into(), args.require_complete) as u8)
}

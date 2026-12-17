//! Why something could not be confirmed. Every `unknown` result carries at least one reason,
//! so "not readable" is never silently reported as "not present".

/// A reason that an input or a fact could not be statically confirmed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reason {
    // --- reading the file system ---
    Symlink,
    NotRegular,
    TooLarge,
    TotalBudget,
    CandidateLimit,
    DepthLimit,
    NotUtf8,
    NonUtf8Path,
    PermissionDenied,
    Io,
    Secret,
    // --- parsing ---
    SyntaxError,
    FrontMatterUnclosed,
    InvalidStructure,
    UnsupportedValue,
    // --- commands and references ---
    ComplexCommand,
    DynamicExpression,
    ReusableWorkflow,
    QuotedPath,
    AbsolutePath,
    OutsideRoot,
    LinkedReference,
    VirtualWorkspace,
    UnknownName,
    InvalidLimit,
    MakefileIncomplete,
}

impl Reason {
    /// Short Japanese description shown in messages.
    pub fn describe(self) -> &'static str {
        match self {
            Reason::Symlink => "シンボリックリンクは追跡しません",
            Reason::NotRegular => "通常ファイルではありません",
            Reason::TooLarge => "1ファイル1 MiBの読み取り上限を超えています",
            Reason::TotalBudget => "読み取り合計32 MiBの上限に達しました",
            Reason::CandidateLimit => "候補ファイル2,000件の上限に達しました",
            Reason::DepthLimit => "探索の深さ12階層の上限に達しました",
            Reason::NotUtf8 => "UTF-8として読めません",
            Reason::NonUtf8Path => "パス名がUTF-8ではありません",
            Reason::PermissionDenied => "権限がなく読めません",
            Reason::Io => "読み取りに失敗しました",
            Reason::Secret => "機密情報の可能性があるファイル名のため本文を開きません",
            Reason::SyntaxError => "構文が不正で内容を確認できません",
            Reason::FrontMatterUnclosed => "YAML front matterが閉じていません",
            Reason::InvalidStructure => "想定した構造ではないため中身を確認できません",
            Reason::UnsupportedValue => "未対応の値です",
            Reason::ComplexCommand => "パイプ・リダイレクト・&&などを含む複雑なシェル行は判定対象外です",
            Reason::DynamicExpression => "変数や式を含むため静的に確定できません",
            Reason::ReusableWorkflow => "再利用ワークフロー（jobs.*.uses）は追跡しません",
            Reason::QuotedPath => "引用符付きのパスは評価しません",
            Reason::AbsolutePath => "絶対パスは評価しません",
            Reason::OutsideRoot => "ルート外への参照は評価しません",
            Reason::LinkedReference => "シンボリックリンクを経由する参照は追跡しません",
            Reason::VirtualWorkspace => "仮想ワークスペースだけで [package] がありません",
            Reason::UnknownName => "名前を確認できないSkillがあります",
            Reason::InvalidLimit => "max_iterations が正の整数でないため比較できません",
            Reason::MakefileIncomplete => "include・パターンルール・変数を使う Makefile はターゲットを確定できません",
        }
    }
}

impl Reason {
    /// What the user can change so that the input becomes statically checkable.
    pub fn fix(self) -> Option<&'static str> {
        Some(match self {
            Reason::Symlink | Reason::LinkedReference => "シンボリックリンクを実体のファイル・ディレクトリに置き換える",
            Reason::NotRegular => "通常ファイルとして置く",
            Reason::TooLarge => "1 MiB以下に分割する",
            Reason::TotalBudget | Reason::CandidateLimit | Reason::DepthLimit => {
                "対象ディレクトリのファイル数や階層を減らす"
            }
            Reason::NotUtf8 => "UTF-8で保存する",
            Reason::NonUtf8Path => "パス名をUTF-8にする",
            Reason::PermissionDenied => "読み取り権限を付ける",
            Reason::Io => "ファイルを読める状態にする",
            Reason::Secret => "機密を含まない名前にする（.env、*.pem、*.key、*.local.* は開きません）",
            Reason::SyntaxError => "構文を直す",
            Reason::FrontMatterUnclosed => "front matter を `---` だけの行で閉じる",
            Reason::InvalidStructure => "期待される構造（配列・マッピングの形）に直す",
            Reason::UnsupportedValue => "対応している形式の値にする",
            Reason::ComplexCommand => "パイプや && を使わない単独行に分ける",
            Reason::DynamicExpression => "変数や式を使わない固定の値にする",
            Reason::ReusableWorkflow => "テストのステップを呼び出し元のワークフローに直接書く",
            Reason::QuotedPath => "引用符を外した相対パスにする",
            Reason::AbsolutePath => "ルートからの相対パスにする",
            Reason::OutsideRoot => "リポジトリ内のファイルを参照する",
            Reason::UnknownName => "CTX-003 の指摘を直して name を読めるようにする",
            Reason::InvalidLimit => "max_iterations を正の整数にする",
            Reason::MakefileIncomplete => "指示書から呼ぶターゲットをルートの Makefile に直接書く",
            Reason::VirtualWorkspace => return None,
        })
    }
}

/// One sentence telling how to make the given reasons go away, or an empty string.
pub fn fix_all(reasons: impl IntoIterator<Item = Reason>) -> String {
    let mut v: Vec<Reason> = reasons.into_iter().collect();
    v.sort();
    v.dedup();
    let mut fixes: Vec<&str> = v.iter().filter_map(|r| r.fix()).collect();
    fixes.dedup();
    if fixes.is_empty() {
        String::new()
    } else {
        format!("根拠の箇所を、{}と静的に確認できます。", fixes.join("、"))
    }
}

/// Join the unique reasons into one Japanese clause, in a stable order.
pub fn describe_all(reasons: impl IntoIterator<Item = Reason>) -> String {
    let mut v: Vec<Reason> = reasons.into_iter().collect();
    v.sort();
    v.dedup();
    v.iter().map(|r| r.describe()).collect::<Vec<_>>().join("、")
}

use std::error::Error;
use std::fmt;

/// Byte and human-readable location of an item in a Markdown document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub column: usize,
}

impl Span {
    pub const fn new(start: usize, end: usize, line: usize, column: usize) -> Self {
        Self {
            start,
            end,
            line,
            column,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
        }
    }
}

/// Stable categories used by callers and CLI diagnostics.
///
/// Error codes use the 0xx mask (`MDLIT001` - `MDLIT099`).
/// Warning codes use the 1xx mask (`MDLIT101` - `MDLIT199`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticCode {
    // Errors (0xx)
    MalformedDeclaration,
    MalformedReference,
    DuplicateId,
    DuplicateRoot,
    MissingExtensionBase,
    RoleConflict,
    MissingReference,
    LanguageMismatch,
    Cycle,
    NoOutput,
    OnceMultipleUse,
    MultipleOutputs,

    // Warnings (1xx)
    UnusedBlock,
    UnrecognizedLanguage,
    UnknownMetadataField,
}

impl DiagnosticCode {
    pub const ALL: &'static [DiagnosticCode] = &[
        Self::MalformedDeclaration,
        Self::MalformedReference,
        Self::DuplicateId,
        Self::DuplicateRoot,
        Self::MissingExtensionBase,
        Self::RoleConflict,
        Self::MissingReference,
        Self::LanguageMismatch,
        Self::Cycle,
        Self::NoOutput,
        Self::OnceMultipleUse,
        Self::MultipleOutputs,
        Self::UnusedBlock,
        Self::UnrecognizedLanguage,
        Self::UnknownMetadataField,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MalformedDeclaration => "MDLIT001",
            Self::MalformedReference => "MDLIT002",
            Self::DuplicateId => "MDLIT003",
            Self::DuplicateRoot => "MDLIT004",
            Self::MissingExtensionBase => "MDLIT005",
            Self::RoleConflict => "MDLIT006",
            Self::MissingReference => "MDLIT007",
            Self::LanguageMismatch => "MDLIT008",
            Self::Cycle => "MDLIT009",
            Self::NoOutput => "MDLIT010",
            Self::OnceMultipleUse => "MDLIT011",
            Self::MultipleOutputs => "MDLIT012",
            Self::UnusedBlock => "MDLIT101",
            Self::UnrecognizedLanguage => "MDLIT102",
            Self::UnknownMetadataField => "MDLIT103",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::MalformedDeclaration => "malformed code block declaration or metadata syntax",
            Self::MalformedReference => "malformed macro reference syntax",
            Self::DuplicateId => "duplicate block ID within the same language",
            Self::DuplicateRoot => {
                "multiple root declarations within the same language or neutral scope"
            }
            Self::MissingExtensionBase => "extension block without a preceding base declaration",
            Self::RoleConflict => "conflict between normal and include-once block roles",
            Self::MissingReference => "reference to an undefined block ID",
            Self::LanguageMismatch => "cross-language reference in language-specific block",
            Self::Cycle => "cyclical macro dependency chain",
            Self::NoOutput => "document contains no named blocks to emit",
            Self::OnceMultipleUse => {
                "include-once macro referenced more than once in an output closure"
            }
            Self::MultipleOutputs => "multiple language outputs inferred without -o destination",
            Self::UnusedBlock => "block is unused or unreachable and will be skipped",
            Self::UnrecognizedLanguage => "unrecognized language tag fallback",
            Self::UnknownMetadataField => "unknown field in inline TOML declaration",
        }
    }

    pub const fn is_warning(self) -> bool {
        matches!(
            self,
            Self::UnusedBlock | Self::UnrecognizedLanguage | Self::UnknownMetadataField
        )
    }

    pub const fn is_warning_by_default(self) -> bool {
        self.is_warning()
    }

    pub const fn default_severity(self) -> Severity {
        if self.is_warning() {
            Severity::Warning
        } else {
            Severity::Error
        }
    }

    /// Return the full Markdown explanation for this diagnostic code.
    pub const fn explain(self) -> &'static str {
        match self {
            Self::MalformedDeclaration => include_str!("../docs/diagnostics/MDLIT001.md"),
            Self::MalformedReference => include_str!("../docs/diagnostics/MDLIT002.md"),
            Self::DuplicateId => include_str!("../docs/diagnostics/MDLIT003.md"),
            Self::DuplicateRoot => include_str!("../docs/diagnostics/MDLIT004.md"),
            Self::MissingExtensionBase => include_str!("../docs/diagnostics/MDLIT005.md"),
            Self::RoleConflict => include_str!("../docs/diagnostics/MDLIT006.md"),
            Self::MissingReference => include_str!("../docs/diagnostics/MDLIT007.md"),
            Self::LanguageMismatch => include_str!("../docs/diagnostics/MDLIT008.md"),
            Self::Cycle => include_str!("../docs/diagnostics/MDLIT009.md"),
            Self::NoOutput => include_str!("../docs/diagnostics/MDLIT010.md"),
            Self::OnceMultipleUse => include_str!("../docs/diagnostics/MDLIT011.md"),
            Self::MultipleOutputs => include_str!("../docs/diagnostics/MDLIT012.md"),
            Self::UnusedBlock => include_str!("../docs/diagnostics/MDLIT101.md"),
            Self::UnrecognizedLanguage => include_str!("../docs/diagnostics/MDLIT102.md"),
            Self::UnknownMetadataField => include_str!("../docs/diagnostics/MDLIT103.md"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub path: String,
    pub span: Span,
}

impl Location {
    pub fn new(path: impl Into<String>, span: Span) -> Self {
        Self {
            path: path.into(),
            span,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelatedLocation {
    pub location: Location,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: DiagnosticCode,
    pub message: String,
    pub location: Option<Location>,
    pub label: Option<String>,
    pub related: Vec<RelatedLocation>,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_diagnostic(formatter, self)
    }
}

impl Diagnostic {
    pub fn error(
        code: DiagnosticCode,
        message: impl Into<String>,
        path: impl Into<String>,
        span: Span,
    ) -> Self {
        Self {
            severity: Severity::Error,
            code,
            message: message.into(),
            location: Some(Location::new(path, span)),
            label: None,
            related: Vec::new(),
        }
    }

    pub fn warning(
        code: DiagnosticCode,
        message: impl Into<String>,
        path: impl Into<String>,
        span: Span,
    ) -> Self {
        Self {
            severity: Severity::Warning,
            code,
            message: message.into(),
            location: Some(Location::new(path, span)),
            label: None,
            related: Vec::new(),
        }
    }

    pub fn without_location(
        severity: Severity,
        code: DiagnosticCode,
        message: impl Into<String>,
    ) -> Self {
        Self {
            severity,
            code,
            message: message.into(),
            location: None,
            label: None,
            related: Vec::new(),
        }
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn primary_label(&self) -> Option<&str> {
        if let Some(label) = &self.label {
            return Some(label.as_str());
        }
        match self.code {
            DiagnosticCode::DuplicateId => Some("ID re-declared here"),
            DiagnosticCode::DuplicateRoot => Some("duplicate root declared here"),
            DiagnosticCode::MissingExtensionBase => {
                Some("extension block declared without a preceding base declaration")
            }
            DiagnosticCode::RoleConflict => Some("conflicting block role"),
            DiagnosticCode::MissingReference => Some("referenced undefined block here"),
            DiagnosticCode::LanguageMismatch => Some("language mismatch"),
            DiagnosticCode::Cycle => Some("cycle closes here"),
            DiagnosticCode::OnceMultipleUse => Some("referenced again here"),
            DiagnosticCode::UnusedBlock => Some("unused block"),
            DiagnosticCode::UnrecognizedLanguage => Some("unrecognized language tag fallback"),
            DiagnosticCode::UnknownMetadataField => Some("unknown metadata field"),
            _ => None,
        }
    }

    pub fn with_related(mut self, location: Location, message: impl Into<String>) -> Self {
        self.related.push(RelatedLocation {
            location,
            message: message.into(),
        });
        self
    }

    pub fn format_with_options(&self, show_spans: bool) -> String {
        struct FormatterWrapper<'a>(&'a Diagnostic, bool);
        impl fmt::Display for FormatterWrapper<'_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write_diagnostic_with_options(f, self.0, self.1)
            }
        }
        format!("{}", FormatterWrapper(self, show_spans))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LitError {
    diagnostics: Vec<Diagnostic>,
}

impl LitError {
    pub fn new(diagnostics: Vec<Diagnostic>) -> Self {
        Self { diagnostics }
    }

    pub fn from_diagnostic(diagnostic: Diagnostic) -> Self {
        Self::new(vec![diagnostic])
    }

    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    pub fn into_diagnostics(self) -> Vec<Diagnostic> {
        self.diagnostics
    }

    pub fn is_empty(&self) -> bool {
        self.diagnostics.is_empty()
    }

    pub fn format_with_options(&self, show_spans: bool) -> String {
        self.diagnostics
            .iter()
            .map(|d| d.format_with_options(show_spans))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

impl fmt::Display for LitError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, diagnostic) in self.diagnostics.iter().enumerate() {
            if index != 0 {
                writeln!(formatter)?;
            }
            write_diagnostic_with_options(formatter, diagnostic, true)?;
        }
        Ok(())
    }
}

impl Error for LitError {}

pub fn write_diagnostic(
    formatter: &mut fmt::Formatter<'_>,
    diagnostic: &Diagnostic,
) -> fmt::Result {
    write_diagnostic_with_options(formatter, diagnostic, true)
}

pub fn write_diagnostic_with_options(
    formatter: &mut fmt::Formatter<'_>,
    diagnostic: &Diagnostic,
    show_spans: bool,
) -> fmt::Result {
    if !show_spans {
        return write_concise_diagnostic(formatter, diagnostic);
    }
    write_verbose_diagnostic(formatter, diagnostic)
}

fn write_concise_diagnostic(
    formatter: &mut fmt::Formatter<'_>,
    diagnostic: &Diagnostic,
) -> fmt::Result {
    if let Some(location) = &diagnostic.location {
        write!(
            formatter,
            "{}:{}:{}: {}[{}]: {}",
            location.path,
            location.span.line,
            location.span.column,
            diagnostic.severity.as_str(),
            diagnostic.code.as_str(),
            diagnostic.message
        )
    } else {
        write!(
            formatter,
            "{}[{}]: {}",
            diagnostic.severity.as_str(),
            diagnostic.code.as_str(),
            diagnostic.message
        )
    }
}

fn visible_width(s: &str) -> usize {
    let mut width = 0;
    let mut in_escape = false;
    for c in s.chars() {
        if c == '\x1b' {
            in_escape = true;
        } else if in_escape {
            if c.is_ascii_alphabetic() {
                in_escape = false;
            }
        } else {
            width += 1;
        }
    }
    width
}

/// Work around an upstream codespan-reporting limitation where context lines
/// added via `after_label_lines` with more digits than the labeled line (e.g. 9 -> 10)
/// cause line number gutters to misalign.
pub fn realign_diagnostic_gutters(rendered: &str) -> String {
    let lines: Vec<&str> = rendered.split('\n').collect();
    let mut snippet_lines = Vec::new();
    let mut vis_cols = Vec::new();

    for (idx, line) in lines.iter().enumerate() {
        for marker in ["│", "┌─", "└─", "·"] {
            if let Some(pos) = line.find(marker) {
                let vcol = visible_width(&line[..pos]);
                snippet_lines.push((idx, vcol));
                vis_cols.push(vcol);
                break;
            }
        }
    }

    if vis_cols.is_empty() {
        return rendered.to_string();
    }

    let max_col = *vis_cols.iter().max().unwrap_or(&0);
    if vis_cols.iter().all(|&v| v == max_col) {
        return rendered.to_string();
    }

    let mut result_lines: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
    for (idx, vcol) in snippet_lines {
        let diff = max_col.saturating_sub(vcol);
        if diff > 0 {
            result_lines[idx] = format!("{}{}", " ".repeat(diff), result_lines[idx]);
        }
    }

    result_lines.join("\n")
}

fn write_verbose_diagnostic(
    formatter: &mut fmt::Formatter<'_>,
    diagnostic: &Diagnostic,
) -> fmt::Result {
    use codespan_reporting::diagnostic::{
        Diagnostic as CsDiagnostic, Label, Severity as CsSeverity,
    };
    use codespan_reporting::files::SimpleFiles;
    use codespan_reporting::term::{self, Config};

    let mut files = SimpleFiles::new();
    let mut file_ids = std::collections::HashMap::new();

    let mut get_file_id = |path: &str| -> Option<usize> {
        if let Some(&id) = file_ids.get(path) {
            return Some(id);
        }
        if let Ok(source) = std::fs::read_to_string(path) {
            let id = files.add(path.to_string(), source);
            file_ids.insert(path.to_string(), id);
            Some(id)
        } else {
            None
        }
    };

    let cs_severity = match diagnostic.severity {
        Severity::Error => CsSeverity::Error,
        Severity::Warning => CsSeverity::Warning,
    };

    let mut cs_diagnostic = CsDiagnostic::new(cs_severity)
        .with_code(diagnostic.code.as_str())
        .with_message(&diagnostic.message);

    let mut labels = Vec::new();

    // Add secondary labels first so primary label takes precedence / appears after
    for related in &diagnostic.related {
        if let Some(file_id) = get_file_id(&related.location.path) {
            labels.push(
                Label::secondary(
                    file_id,
                    related.location.span.start..related.location.span.end,
                )
                .with_message(&related.message),
            );
        }
    }

    if let Some(location) = &diagnostic.location {
        if let Some(file_id) = get_file_id(&location.path) {
            let mut label = Label::primary(file_id, location.span.start..location.span.end);
            if let Some(msg) = diagnostic.primary_label() {
                label = label.with_message(msg);
            }
            labels.push(label);
        } else {
            return write_concise_diagnostic(formatter, diagnostic);
        }
    }

    if !labels.is_empty() {
        cs_diagnostic = cs_diagnostic.with_labels(labels);
    }

    let config = Config {
        before_label_lines: 1,
        after_label_lines: 1,
        ..Default::default()
    };

    let mut rendered = String::new();
    if term::emit_to_string(&mut rendered, &config, &files, &cs_diagnostic).is_ok() {
        let aligned = realign_diagnostic_gutters(&rendered);
        write!(formatter, "{}", aligned.trim_end_matches('\n'))
    } else {
        write_concise_diagnostic(formatter, diagnostic)
    }
}

/// Emit a diagnostic to stderr using `StandardStream` with automatic terminal color detection
/// and Unicode box-drawing diagnostics.
pub fn emit_diagnostic_to_stderr(diagnostic: &Diagnostic, show_spans: bool) {
    if !show_spans {
        eprintln!("{}", diagnostic.format_with_options(false));
        return;
    }
    use codespan_reporting::diagnostic::{
        Diagnostic as CsDiagnostic, Label, Severity as CsSeverity,
    };
    use codespan_reporting::files::SimpleFiles;
    use codespan_reporting::term::{
        self,
        termcolor::{Buffer, ColorChoice, StandardStream},
        Config,
    };

    let mut files = SimpleFiles::new();
    let mut file_ids = std::collections::HashMap::new();

    let mut get_file_id = |path: &str| -> Option<usize> {
        if let Some(&id) = file_ids.get(path) {
            return Some(id);
        }
        if let Ok(source) = std::fs::read_to_string(path) {
            let id = files.add(path.to_string(), source);
            file_ids.insert(path.to_string(), id);
            Some(id)
        } else {
            None
        }
    };

    let cs_severity = match diagnostic.severity {
        Severity::Error => CsSeverity::Error,
        Severity::Warning => CsSeverity::Warning,
    };

    let mut cs_diagnostic = CsDiagnostic::new(cs_severity)
        .with_code(diagnostic.code.as_str())
        .with_message(&diagnostic.message);

    let mut labels = Vec::new();

    for related in &diagnostic.related {
        if let Some(file_id) = get_file_id(&related.location.path) {
            labels.push(
                Label::secondary(
                    file_id,
                    related.location.span.start..related.location.span.end,
                )
                .with_message(&related.message),
            );
        }
    }

    if let Some(location) = &diagnostic.location {
        if let Some(file_id) = get_file_id(&location.path) {
            let mut label = Label::primary(file_id, location.span.start..location.span.end);
            if let Some(msg) = diagnostic.primary_label() {
                label = label.with_message(msg);
            }
            labels.push(label);
        } else {
            eprintln!("{}", diagnostic.format_with_options(false));
            return;
        }
    }

    if !labels.is_empty() {
        cs_diagnostic = cs_diagnostic.with_labels(labels);
    }

    let config = Config {
        before_label_lines: 1,
        after_label_lines: 1,
        ..Default::default()
    };

    use std::io::IsTerminal;

    let color_choice = if std::io::stderr().is_terminal() {
        ColorChoice::Auto
    } else {
        ColorChoice::Never
    };
    let mut buffer = if color_choice == ColorChoice::Never {
        Buffer::no_color()
    } else {
        Buffer::ansi()
    };
    if term::emit_to_write_style(&mut buffer, &config, &files, &cs_diagnostic).is_ok() {
        let rendered = String::from_utf8_lossy(buffer.as_slice());
        let aligned = realign_diagnostic_gutters(&rendered);
        let mut writer = StandardStream::stderr(color_choice);
        use std::io::Write;
        let _ = write!(writer, "{}", aligned);
    } else {
        eprintln!("{}", diagnostic.format_with_options(false));
    }
}

/// Emit all diagnostics in a `LitError` to stderr using automatic color and Unicode formatting.
pub fn emit_error_to_stderr(error: &LitError, show_spans: bool) {
    for diagnostic in error.diagnostics() {
        emit_diagnostic_to_stderr(diagnostic, show_spans);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_concise_diagnostics() {
        let diagnostic = Diagnostic::error(
            DiagnosticCode::MalformedDeclaration,
            "bad declaration",
            "test.md",
            Span::new(0, 10, 1, 1),
        )
        .with_related(
            Location::new("test.md", Span::new(20, 30, 3, 5)),
            "related here",
        );

        let concise = diagnostic.format_with_options(false);
        assert_eq!(concise, "test.md:1:1: error[MDLIT001]: bad declaration");
    }

    #[test]
    fn formats_diagnostics_without_location() {
        let diagnostic = Diagnostic::without_location(
            Severity::Error,
            DiagnosticCode::NoOutput,
            "document has no named blocks to emit",
        );
        assert_eq!(
            diagnostic.format_with_options(false),
            "error[MDLIT010]: document has no named blocks to emit"
        );
    }

    #[test]
    fn all_diagnostic_codes_have_non_empty_explanations() {
        for &code in DiagnosticCode::ALL {
            let explanation = code.explain();
            assert!(
                !explanation.is_empty(),
                "code {} has empty explain text",
                code.as_str()
            );
            assert!(
                explanation.starts_with(&format!("# {}:", code.as_str())),
                "code {} explanation must start with header `# {}:`",
                code.as_str(),
                code.as_str(),
            );
            assert!(
                explanation.contains("## Rationale"),
                "code {} missing Rationale section",
                code.as_str()
            );
            assert!(
                explanation.contains("## Erroneous Markdown Example"),
                "code {} missing Example section",
                code.as_str()
            );
            assert!(
                explanation.contains("## Remediation"),
                "code {} missing Remediation section",
                code.as_str()
            );
            assert!(
                explanation.is_ascii(),
                "code {} explanation must be ASCII only",
                code.as_str()
            );
        }
    }

    #[test]
    fn severity_mask_matches_code_numbers() {
        for &code in DiagnosticCode::ALL {
            let code_str = code.as_str();
            let num: usize = code_str.strip_prefix("MDLIT").unwrap().parse().unwrap();
            if code.is_warning() {
                assert!(
                    (100..200).contains(&num),
                    "warning {} must use 1xx mask",
                    code_str
                );
            } else {
                assert!(num < 100, "error {} must use 0xx mask", code_str);
            }
        }
    }

    #[test]
    fn diagnostic_docs_trigger_documented_diagnostics() {
        use crate::parse::parse_document;
        use crate::resolve::{plan_all_outputs, validate_document};
        use std::collections::BTreeSet;
        use std::path::Path;

        let docs_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/diagnostics");
        let mut found_codes = BTreeSet::new();

        let entries = std::fs::read_dir(&docs_dir)
            .unwrap_or_else(|e| panic!("failed to read directory {}: {e}", docs_dir.display()));

        for entry in entries {
            let entry = entry.expect("valid dir entry");
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("md") {
                continue;
            }

            let stem = path.file_stem().unwrap().to_str().unwrap().to_string();
            assert!(
                stem.starts_with("MDLIT"),
                "unexpected filename in docs/diagnostics: {stem}"
            );
            found_codes.insert(stem.clone());

            let content = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));

            assert!(content.is_ascii(), "{stem}.md must be ASCII only");
            assert!(
                content.starts_with(&format!("# {stem}:")),
                "{stem}.md must start with `# {stem}:`, got:\n{content}"
            );
            assert!(
                content.contains("## Rationale"),
                "{stem}.md missing ## Rationale"
            );
            assert!(
                content.contains("## Erroneous Markdown Example"),
                "{stem}.md missing ## Erroneous Markdown Example"
            );
            assert!(
                content.contains("## Remediation"),
                "{stem}.md missing ## Remediation"
            );

            // Execute the document and verify it produces the documented code.
            let parsed = parse_document(format!("{stem}.md"), &content);
            let triggered = match parsed {
                Err(err) => err.diagnostics().iter().any(|d| d.code.as_str() == stem),
                Ok(doc) => {
                    if doc.warnings.iter().any(|w| w.code.as_str() == stem) {
                        true
                    } else {
                        match validate_document(&doc) {
                            Err(err) => err.diagnostics().iter().any(|d| d.code.as_str() == stem),
                            Ok(report) => {
                                if report.warnings.iter().any(|w| w.code.as_str() == stem) {
                                    true
                                } else {
                                    match plan_all_outputs(&doc) {
                                        Ok(outputs) => {
                                            if stem == "MDLIT010" {
                                                outputs.is_empty()
                                            } else if stem == "MDLIT012" {
                                                outputs.len() > 1
                                            } else {
                                                outputs.iter().any(|out| {
                                                    out.warnings
                                                        .iter()
                                                        .any(|w| w.code.as_str() == stem)
                                                })
                                            }
                                        }
                                        Err(err) => err
                                            .diagnostics()
                                            .iter()
                                            .any(|d| d.code.as_str() == stem),
                                    }
                                }
                            }
                        }
                    }
                }
            };

            assert!(
                triggered,
                "docs/diagnostics/{stem}.md did not trigger its documented diagnostic {stem}"
            );
        }

        // Verify two-way completeness: every DiagnosticCode::ALL has a file
        for &code in DiagnosticCode::ALL {
            assert!(
                found_codes.contains(code.as_str()),
                "DiagnosticCode::{} is missing its docs/diagnostics/{}.md file",
                code.as_str(),
                code.as_str()
            );
        }
        assert_eq!(
            found_codes.len(),
            DiagnosticCode::ALL.len(),
            "mismatch between docs/diagnostics count and DiagnosticCode::ALL"
        );
    }
}

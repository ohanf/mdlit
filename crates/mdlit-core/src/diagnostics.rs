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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticCode {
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
    UnsupportedLanguage,
    InvalidArguments,
    Io,
    Execution,
    MultipleOutputs,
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
        Self::UnsupportedLanguage,
        Self::InvalidArguments,
        Self::Io,
        Self::Execution,
        Self::MultipleOutputs,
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
            Self::UnsupportedLanguage => "MDLIT012",
            Self::InvalidArguments => "MDLIT013",
            Self::Io => "MDLIT014",
            Self::Execution => "MDLIT015",
            Self::MultipleOutputs => "MDLIT016",
            Self::UnknownMetadataField => "MDLIT017",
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
            Self::UnsupportedLanguage => "unsupported language tag fallback",
            Self::InvalidArguments => "invalid command-line arguments or options",
            Self::Io => "file I/O failure",
            Self::Execution => "code execution error",
            Self::MultipleOutputs => "multiple language outputs inferred without -o destination",
            Self::UnknownMetadataField => "unknown field in inline TOML declaration",
        }
    }

    pub const fn is_warning_by_default(self) -> bool {
        matches!(self, Self::UnsupportedLanguage | Self::UnknownMetadataField)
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
        write!(formatter, "{}", rendered.trim_end_matches('\n'))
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
        termcolor::{ColorChoice, StandardStream},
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
    let mut writer = StandardStream::stderr(color_choice);
    if term::emit_to_write_style(&mut writer, &config, &files, &cs_diagnostic).is_err() {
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
            DiagnosticCode::InvalidArguments,
            "missing arguments",
        );
        assert_eq!(
            diagnostic.format_with_options(false),
            "error[MDLIT013]: missing arguments"
        );
    }
}

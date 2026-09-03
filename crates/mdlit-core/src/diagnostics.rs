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
            related: Vec::new(),
        }
    }

    pub fn with_related(mut self, location: Location, message: impl Into<String>) -> Self {
        self.related.push(RelatedLocation {
            location,
            message: message.into(),
        });
        self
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
}

impl fmt::Display for LitError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, diagnostic) in self.diagnostics.iter().enumerate() {
            if index != 0 {
                writeln!(formatter)?;
            }
            write_diagnostic(formatter, diagnostic)?;
        }
        Ok(())
    }
}

impl Error for LitError {}

pub fn write_diagnostic(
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
        )?;
    } else {
        write!(
            formatter,
            "{}[{}]: {}",
            diagnostic.severity.as_str(),
            diagnostic.code.as_str(),
            diagnostic.message
        )?;
    }

    for related in &diagnostic.related {
        writeln!(formatter)?;
        write!(
            formatter,
            "  note: {}:{}:{}: {}",
            related.location.path,
            related.location.span.line,
            related.location.span.column,
            related.message
        )?;
    }

    Ok(())
}

mod diagnostics;
mod parse;
mod resolve;

pub use diagnostics::{
    Diagnostic, DiagnosticCode, LitError, Location, RelatedLocation, Severity, Span,
};
pub use parse::{canonical_language, parse_document, Block, BlockRole, Document, Reference};
pub use resolve::{
    emit_document, language_suffix, plan_all_outputs, validate_document, LanguageOutput,
    Resolution, ValidationReport,
};

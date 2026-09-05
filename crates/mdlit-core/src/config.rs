use std::collections::BTreeMap;

#[cfg(feature = "frontmatter")]
use crate::diagnostics::DiagnosticCode;
use crate::diagnostics::{Diagnostic, Span};

/// Configuration options specified at the document level (via YAML frontmatter)
/// or at the project level (via `mdlit.toml`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "frontmatter", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "frontmatter", serde(default))]
pub struct MdlitConfig {
    /// Target output file or destination directory (used by emit when `-o` is omitted).
    pub output: Option<String>,
    /// Target language filter / selection.
    pub language: Option<String>,
    /// Whether warnings should be denied / treated as errors.
    pub deny_warnings: Option<bool>,
    /// Whether diagnostic excerpts and caret spans should be included in diagnostics.
    pub diagnostic_spans: Option<bool>,
    /// Custom language tag to file extension mappings (e.g. "custom_dsl" -> ".dsl").
    pub extensions: BTreeMap<String, String>,
}

impl MdlitConfig {
    /// Return the configured extension for a language tag, if any.
    pub fn extension_for(&self, language: &str) -> Option<&str> {
        self.extensions.get(language).map(String::as_str)
    }

    /// Whether warnings should be treated as fatal errors.
    pub fn should_deny_warnings(&self) -> bool {
        self.deny_warnings.unwrap_or(false)
    }

    /// Whether diagnostic excerpts and caret spans should be displayed (defaults to `true`).
    pub fn show_spans(&self) -> bool {
        self.diagnostic_spans.unwrap_or(true)
    }

    /// Merges another configuration onto `self`. Values in `other` take precedence
    /// if they are specified (`Some`), and extensions are merged (with `other` taking precedence).
    pub fn merge(&mut self, other: MdlitConfig) {
        if other.output.is_some() {
            self.output = other.output;
        }
        if other.language.is_some() {
            self.language = other.language;
        }
        if other.deny_warnings.is_some() {
            self.deny_warnings = other.deny_warnings;
        }
        if other.diagnostic_spans.is_some() {
            self.diagnostic_spans = other.diagnostic_spans;
        }
        self.extensions.extend(other.extensions);
    }

    /// Merge another configuration onto `self` and return the updated struct.
    pub fn merged(mut self, other: MdlitConfig) -> Self {
        self.merge(other);
        self
    }
}

/// Parse YAML frontmatter text into an `MdlitConfig`, recording warnings for any issues.
#[cfg(feature = "frontmatter")]
pub fn parse_frontmatter(
    path: &str,
    yaml_text: &str,
    span: Span,
    warnings: &mut Vec<Diagnostic>,
) -> MdlitConfig {
    let parsed: serde_yaml::Value = match serde_yaml::from_str(yaml_text) {
        Ok(v) => v,
        Err(err) => {
            warnings.push(Diagnostic::warning(
                DiagnosticCode::MalformedFrontmatter,
                format!("malformed YAML frontmatter: {err}"),
                path,
                span,
            ));
            return MdlitConfig::default();
        }
    };

    let mapping = match parsed {
        serde_yaml::Value::Mapping(m) => m,
        serde_yaml::Value::Null => return MdlitConfig::default(),
        _ => {
            warnings.push(Diagnostic::warning(
                DiagnosticCode::MalformedFrontmatter,
                "frontmatter root must be a YAML mapping (dictionary)",
                path,
                span,
            ));
            return MdlitConfig::default();
        }
    };

    let mdlit_key = serde_yaml::Value::String("mdlit".to_string());
    let mdlit_val = match mapping.get(&mdlit_key) {
        Some(val) => val,
        None => return MdlitConfig::default(),
    };

    let mdlit_map = match mdlit_val {
        serde_yaml::Value::Mapping(m) => m,
        serde_yaml::Value::Null => return MdlitConfig::default(),
        _ => {
            warnings.push(Diagnostic::warning(
                DiagnosticCode::MalformedFrontmatter,
                "`mdlit` in frontmatter must be a mapping (dictionary)",
                path,
                span,
            ));
            return MdlitConfig::default();
        }
    };

    let mut config = MdlitConfig::default();

    for (k, v) in mdlit_map {
        let key_str = match k.as_str() {
            Some(s) => s,
            None => {
                warnings.push(Diagnostic::warning(
                    DiagnosticCode::MalformedFrontmatter,
                    "keys in `mdlit` frontmatter mapping must be strings",
                    path,
                    span,
                ));
                continue;
            }
        };

        match key_str {
            "output" => match v.as_str() {
                Some(s) => config.output = Some(s.to_string()),
                None => warnings.push(Diagnostic::warning(
                    DiagnosticCode::MalformedFrontmatter,
                    "field `output` in `mdlit` frontmatter must be a string",
                    path,
                    span,
                )),
            },
            "language" => match v.as_str() {
                Some(s) => config.language = Some(s.to_string()),
                None => warnings.push(Diagnostic::warning(
                    DiagnosticCode::MalformedFrontmatter,
                    "field `language` in `mdlit` frontmatter must be a string",
                    path,
                    span,
                )),
            },
            "deny_warnings" | "deny-warnings" => match v.as_bool() {
                Some(b) => config.deny_warnings = Some(b),
                None => warnings.push(Diagnostic::warning(
                    DiagnosticCode::MalformedFrontmatter,
                    "field `deny_warnings` in `mdlit` frontmatter must be a boolean",
                    path,
                    span,
                )),
            },
            "diagnostic_spans" | "diagnostic-spans" | "show_spans" | "show-spans" => {
                match v.as_bool() {
                    Some(b) => config.diagnostic_spans = Some(b),
                    None => warnings.push(Diagnostic::warning(
                        DiagnosticCode::MalformedFrontmatter,
                        "field `diagnostic_spans` in `mdlit` frontmatter must be a boolean",
                        path,
                        span,
                    )),
                }
            }
            "extensions" => match v.as_mapping() {
                Some(ext_map) => {
                    for (ext_k, ext_v) in ext_map {
                        let lang = ext_k.as_str();
                        let ext = ext_v.as_str();
                        match (lang, ext) {
                            (Some(l), Some(e)) => {
                                let normalized = if e.starts_with('.') {
                                    e.to_string()
                                } else {
                                    format!(".{e}")
                                };
                                config.extensions.insert(l.to_string(), normalized);
                            }
                            _ => {
                                warnings.push(Diagnostic::warning(
                                    DiagnosticCode::MalformedFrontmatter,
                                    "entries in `extensions` must be string language tags mapped to string suffixes",
                                    path,
                                    span,
                                ));
                            }
                        }
                    }
                }
                None => warnings.push(Diagnostic::warning(
                    DiagnosticCode::MalformedFrontmatter,
                    "field `extensions` in `mdlit` frontmatter must be a mapping",
                    path,
                    span,
                )),
            },
            unknown => {
                warnings.push(Diagnostic::warning(
                    DiagnosticCode::UnknownFrontmatterField,
                    format!("unknown field `{unknown}` in frontmatter `mdlit` configuration"),
                    path,
                    span,
                ));
            }
        }
    }

    config
}

/// Fallback when `frontmatter` feature is not enabled: frontmatter is ignored.
#[cfg(not(feature = "frontmatter"))]
pub fn parse_frontmatter(
    _path: &str,
    _yaml_text: &str,
    _span: Span,
    _warnings: &mut Vec<Diagnostic>,
) -> MdlitConfig {
    MdlitConfig::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_frontmatter_with_all_options() {
        let yaml = r#"
title: Demo Document
author: Test Author
mdlit:
  output: dist/bundle.py
  language: python
  deny_warnings: true
  diagnostic_spans: false
  extensions:
    custom_dsl: .dsl
    lua: lua
"#;
        let mut warnings = Vec::new();
        let config = parse_frontmatter("test.md", yaml, Span::new(0, 0, 1, 1), &mut warnings);
        #[cfg(feature = "frontmatter")]
        {
            assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
            assert_eq!(config.output.as_deref(), Some("dist/bundle.py"));
            assert_eq!(config.language.as_deref(), Some("python"));
            assert_eq!(config.deny_warnings, Some(true));
            assert_eq!(config.diagnostic_spans, Some(false));
            assert!(!config.show_spans());
            assert_eq!(
                config.extensions.get("custom_dsl").map(String::as_str),
                Some(".dsl")
            );
            assert_eq!(
                config.extensions.get("lua").map(String::as_str),
                Some(".lua")
            );
        }
        #[cfg(not(feature = "frontmatter"))]
        {
            assert_eq!(config, MdlitConfig::default());
        }
    }

    #[test]
    fn frontmatter_without_mdlit_is_ignored_cleanly() {
        let yaml = "title: Static Site Post\ndate: 2026-09-04\ntags: [a, b]\n";
        let mut warnings = Vec::new();
        let config = parse_frontmatter("test.md", yaml, Span::new(0, 0, 1, 1), &mut warnings);
        assert!(warnings.is_empty());
        assert_eq!(config, MdlitConfig::default());
    }

    #[test]
    fn malformed_yaml_emits_warning() {
        let yaml = "title: 'unclosed single quote\n";
        let mut warnings = Vec::new();
        let config = parse_frontmatter("test.md", yaml, Span::new(0, 0, 1, 1), &mut warnings);
        #[cfg(feature = "frontmatter")]
        {
            assert_eq!(warnings.len(), 1);
            assert_eq!(warnings[0].code, DiagnosticCode::MalformedFrontmatter);
        }
        assert_eq!(config, MdlitConfig::default());
    }

    #[test]
    fn non_mapping_mdlit_emits_warning() {
        let yaml = "mdlit: 42\n";
        let mut warnings = Vec::new();
        let config = parse_frontmatter("test.md", yaml, Span::new(0, 0, 1, 1), &mut warnings);
        #[cfg(feature = "frontmatter")]
        {
            assert_eq!(warnings.len(), 1);
            assert_eq!(warnings[0].code, DiagnosticCode::MalformedFrontmatter);
        }
        assert_eq!(config, MdlitConfig::default());
    }

    #[test]
    fn unknown_frontmatter_field_emits_warning() {
        let yaml = "mdlit:\n  output: foo.py\n  priority: 10\n";
        let mut warnings = Vec::new();
        let config = parse_frontmatter("test.md", yaml, Span::new(0, 0, 1, 1), &mut warnings);
        #[cfg(feature = "frontmatter")]
        {
            assert_eq!(warnings.len(), 1);
            assert_eq!(warnings[0].code, DiagnosticCode::UnknownFrontmatterField);
            assert_eq!(config.output.as_deref(), Some("foo.py"));
        }
        #[cfg(not(feature = "frontmatter"))]
        {
            let _ = config;
        }
    }

    #[test]
    fn merge_overrides_specified_fields_and_preserves_unspecified() {
        let mut base = MdlitConfig {
            output: Some("base.py".to_string()),
            language: Some("python".to_string()),
            deny_warnings: Some(false),
            diagnostic_spans: Some(true),
            extensions: [("dsl".to_string(), ".dsl".to_string())].into(),
        };

        let override_config = MdlitConfig {
            output: Some("override.py".to_string()),
            language: None,
            deny_warnings: Some(true),
            diagnostic_spans: Some(false),
            extensions: [("custom".to_string(), ".cst".to_string())].into(),
        };

        base.merge(override_config);

        assert_eq!(base.output.as_deref(), Some("override.py"));
        assert_eq!(base.language.as_deref(), Some("python"));
        assert_eq!(base.deny_warnings, Some(true));
        assert!(base.should_deny_warnings());
        assert_eq!(base.diagnostic_spans, Some(false));
        assert!(!base.show_spans());
        assert_eq!(base.extension_for("dsl"), Some(".dsl"));
        assert_eq!(base.extension_for("custom"), Some(".cst"));
    }

    #[test]
    fn empty_merge_does_not_alter_config() {
        let base = MdlitConfig {
            output: Some("main.py".to_string()),
            language: Some("python".to_string()),
            deny_warnings: Some(false),
            diagnostic_spans: None,
            extensions: [("py".to_string(), ".py".to_string())].into(),
        };

        let merged = base.clone().merged(MdlitConfig::default());
        assert_eq!(base, merged);
        assert!(!merged.should_deny_warnings());
        assert!(merged.show_spans());
    }
}

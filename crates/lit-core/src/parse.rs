use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

use crate::diagnostics::{Diagnostic, DiagnosticCode, LitError, Span};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockRole {
    Unnamed,
    Normal,
    Once,
    Root,
}

impl BlockRole {
    pub const fn is_named(self) -> bool {
        matches!(self, Self::Normal | Self::Once)
    }

    pub const fn is_once(self) -> bool {
        matches!(self, Self::Once)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub id: String,
    pub indentation: String,
    pub span: Span,
    /// Start of the complete reference line within its block body.
    pub line_start: usize,
    /// End of the reference line content, excluding its line ending.
    pub line_end: usize,
    pub line_ending: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub language: String,
    pub raw_language: String,
    /// Raw info string after the opening fence marker.
    pub info: String,
    pub id: Option<String>,
    pub role: BlockRole,
    pub extension: bool,
    pub body: String,
    pub span: Span,
    pub body_span: Span,
    pub order: usize,
    pub references: Vec<Reference>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub path: String,
    pub blocks: Vec<Block>,
}

impl Document {
    pub fn parse(path: impl Into<String>, source: &str) -> Result<Self, LitError> {
        parse_document(path, source)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Declaration {
    id: Option<String>,
    role: BlockRole,
    extension: bool,
}

struct PendingBlock {
    start: usize,
    end: usize,
    info: String,
    body: String,
    body_source_start: usize,
    body_source_end: usize,
    first_text_offset: Option<usize>,
}

/// Parse fenced Markdown blocks using pulldown-cmark's CommonMark/GFM event
/// stream. Unnamed fenced blocks are retained in the document model but have
/// [`BlockRole::Unnamed`].
pub fn parse_document(path: impl Into<String>, source: &str) -> Result<Document, LitError> {
    let path = path.into();
    let mut blocks = Vec::new();
    let mut diagnostics = Vec::new();
    let mut pending: Option<PendingBlock> = None;

    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_FOOTNOTES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_GFM);

    for (event, range) in Parser::new_ext(source, options).into_offset_iter() {
        match event {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) => {
                let body_source_start = opening_body_offset(source, range.start);
                pending = Some(PendingBlock {
                    start: range.start,
                    end: range.end,
                    info: raw_info_string(source, range.start, info.as_ref()),
                    body: String::new(),
                    body_source_start,
                    body_source_end: body_source_start,
                    first_text_offset: None,
                });
            }
            Event::Text(text) if pending.is_some() => {
                if let Some(block) = pending.as_mut() {
                    if block.first_text_offset.is_none() {
                        block.first_text_offset = Some(range.start);
                        block.body_source_start = range.start;
                    }
                    block.body.push_str(&text);
                    block.body_source_end = range.end;
                }
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some(mut block) = pending.take() {
                    block.end = range.end;
                    let span = span_at(source, block.start, block.end);
                    let body_start = block
                        .first_text_offset
                        .unwrap_or(block.body_source_start)
                        .min(source.len());
                    let body_end = block
                        .first_text_offset
                        .map(|_| block.body_source_end)
                        .unwrap_or(body_start)
                        .min(source.len());
                    let body_span = span_at(source, body_start, body_end.max(body_start));

                    let (raw_language, language, declaration) =
                        match parse_info(&block.info, &path, span) {
                            Ok(value) => value,
                            Err(diagnostic) => {
                                diagnostics.push(diagnostic);
                                continue;
                            }
                        };

                    let references = if declaration.role != BlockRole::Unnamed {
                        match parse_references(&block.body, body_start, source, &path) {
                            Ok(references) => references,
                            Err(reference_diagnostics) => {
                                diagnostics.extend(reference_diagnostics);
                                Vec::new()
                            }
                        }
                    } else {
                        Vec::new()
                    };

                    blocks.push(Block {
                        language,
                        raw_language,
                        info: block.info,
                        id: declaration.id,
                        role: declaration.role,
                        extension: declaration.extension,
                        body: block.body,
                        span,
                        body_span,
                        order: blocks.len(),
                        references,
                    });
                }
            }
            _ => {}
        }
    }

    if diagnostics.is_empty() {
        Ok(Document { path, blocks })
    } else {
        Err(LitError::new(diagnostics))
    }
}

/// Canonicalize language labels used by the graph and CLI.
pub fn canonical_language(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "py" | "py3" | "python3" => "python".to_string(),
        "rs" => "rust".to_string(),
        other => other.to_string(),
    }
}

fn parse_info(
    info: &str,
    path: &str,
    span: Span,
) -> Result<(String, String, Declaration), Diagnostic> {
    let trimmed = info.trim_start();
    if trimmed.is_empty() {
        return Ok((
            String::new(),
            String::new(),
            Declaration {
                id: None,
                role: BlockRole::Unnamed,
                extension: false,
            },
        ));
    }

    let language_end = trimmed
        .char_indices()
        .find(|(_, character)| character.is_whitespace())
        .map(|(index, _)| index)
        .unwrap_or(trimmed.len());
    let raw_language = trimmed[..language_end].to_string();
    let language = canonical_language(&raw_language);
    let rest = &trimmed[language_end..];
    let declaration_text = rest.trim_start();

    if !declaration_text.starts_with('$') {
        return Ok((
            raw_language,
            language,
            Declaration {
                id: None,
                role: BlockRole::Unnamed,
                extension: false,
            },
        ));
    }

    let declaration = parse_declaration(declaration_text).map_err(|message| {
        Diagnostic::error(DiagnosticCode::MalformedDeclaration, message, path, span)
    })?;

    Ok((raw_language, language, declaration))
}

fn parse_declaration(text: &str) -> Result<Declaration, String> {
    if text == "$" || text.starts_with("$ ") || text.starts_with("$\t") {
        return Err("block declaration has an empty ID".to_string());
    }

    if let Some(tail) = text.strip_prefix("$[*]") {
        if tail.trim_start().starts_with('+') {
            return Err("root block cannot be extended".to_string());
        }
        if !tail.is_empty() && !tail.chars().next().is_some_and(char::is_whitespace) {
            return Err("malformed root declaration; expected `$[*]`".to_string());
        }
        return Ok(Declaration {
            id: None,
            role: BlockRole::Root,
            extension: false,
        });
    }

    if text.starts_with("$[") {
        let close = text
            .find(']')
            .ok_or_else(|| "malformed include-once declaration; missing closing `]`".to_string())?;
        let id = text[2..close].trim();
        if id.is_empty() {
            return Err("include-once declaration has an empty ID".to_string());
        }
        let mut tail = &text[close + 1..];
        let extension = if tail.starts_with('+') {
            tail = &tail[1..];
            true
        } else {
            false
        };
        if !tail.is_empty() && !tail.chars().next().is_some_and(char::is_whitespace) {
            return Err("malformed include-once declaration after `]`".to_string());
        }
        return Ok(Declaration {
            id: Some(id.to_string()),
            role: BlockRole::Once,
            extension,
        });
    }

    if text.starts_with("${") {
        let close = text
            .find('}')
            .ok_or_else(|| "malformed braced declaration; missing closing `}`".to_string())?;
        let id = text[2..close].trim();
        if id.is_empty() {
            return Err("braced declaration has an empty ID".to_string());
        }
        let mut tail = &text[close + 1..];
        let extension = if tail.starts_with('+') {
            tail = &tail[1..];
            true
        } else {
            false
        };
        if !tail.is_empty() && !tail.chars().next().is_some_and(char::is_whitespace) {
            return Err("malformed braced declaration after `}`".to_string());
        }
        return Ok(Declaration {
            id: Some(id.to_string()),
            role: BlockRole::Normal,
            extension,
        });
    }

    let token_end = text
        .char_indices()
        .find(|(_, character)| character.is_whitespace())
        .map(|(index, _)| index)
        .unwrap_or(text.len());
    let token = &text[..token_end];
    let mut id = token.strip_prefix('$').unwrap_or_default().to_string();
    if id.is_empty() {
        return Err("block declaration has an empty ID".to_string());
    }
    let extension = id.ends_with('+');
    if extension {
        id.pop();
    }
    if id.is_empty() {
        return Err("block declaration has an empty ID".to_string());
    }
    if id
        .chars()
        .any(|character| matches!(character, '[' | ']' | '{' | '}'))
    {
        return Err("malformed block declaration".to_string());
    }

    Ok(Declaration {
        id: Some(id),
        role: BlockRole::Normal,
        extension,
    })
}

fn parse_references(
    body: &str,
    body_source_start: usize,
    source: &str,
    path: &str,
) -> Result<Vec<Reference>, Vec<Diagnostic>> {
    let mut references = Vec::new();
    let mut diagnostics = Vec::new();
    let mut line_start = 0;

    while line_start < body.len() {
        let (content_end, next_line_start, line_ending) = line_bounds(body, line_start);
        let line = &body[line_start..content_end];
        let indentation_end = line
            .as_bytes()
            .iter()
            .take_while(|byte| **byte == b' ' || **byte == b'\t')
            .count();
        let indentation = &line[..indentation_end];
        let remainder = &line[indentation_end..];

        if remainder.starts_with("@{") {
            let at = line_start + indentation_end;
            let diagnostic_span = span_at(
                source,
                body_source_start.saturating_add(at),
                body_source_start.saturating_add((at + remainder.len()).min(body.len())),
            );
            let close = remainder.find('}');
            let Some(close) = close else {
                diagnostics.push(Diagnostic::error(
                    DiagnosticCode::MalformedReference,
                    "malformed reference; missing closing `}`",
                    path,
                    diagnostic_span,
                ));
                line_start = next_line_start;
                continue;
            };
            let id = remainder[2..close].trim();
            let trailing = &remainder[close + 1..];
            if id.is_empty() {
                diagnostics.push(Diagnostic::error(
                    DiagnosticCode::MalformedReference,
                    "reference has an empty ID",
                    path,
                    diagnostic_span,
                ));
            } else if !trailing.chars().all(char::is_whitespace) {
                diagnostics.push(Diagnostic::error(
                    DiagnosticCode::MalformedReference,
                    "malformed reference; only trailing whitespace may follow `@{id}`",
                    path,
                    diagnostic_span,
                ));
            } else {
                let reference_end = at + close + 1;
                references.push(Reference {
                    id: id.to_string(),
                    indentation: indentation.to_string(),
                    span: span_at(
                        source,
                        body_source_start.saturating_add(at),
                        body_source_start.saturating_add(reference_end),
                    ),
                    line_start,
                    line_end: content_end,
                    line_ending: line_ending.to_string(),
                });
            }
        }

        if next_line_start >= body.len() {
            break;
        }
        line_start = next_line_start;
    }

    if diagnostics.is_empty() {
        Ok(references)
    } else {
        Err(diagnostics)
    }
}

fn line_bounds(body: &str, line_start: usize) -> (usize, usize, &str) {
    let remainder = &body[line_start..];
    let newline = remainder.find('\n');
    match newline {
        Some(relative) => {
            let newline_offset = line_start + relative;
            let mut content_end = newline_offset;
            if content_end > line_start && body.as_bytes()[content_end - 1] == b'\r' {
                content_end -= 1;
            }
            (
                content_end,
                newline_offset + 1,
                &body[content_end..newline_offset + 1],
            )
        }
        None => (body.len(), body.len(), ""),
    }
}

fn raw_info_string(source: &str, start: usize, fallback: &str) -> String {
    let source_start = start.min(source.len());
    let remainder = &source[source_start..];
    let line_end = remainder.find('\n').unwrap_or(remainder.len());
    let line = &remainder[..line_end];
    let Some(fence_start) = line.find(['`', '~']) else {
        return fallback.to_string();
    };
    let fence = line.as_bytes()[fence_start];
    let fence_end = fence_start
        + line.as_bytes()[fence_start..]
            .iter()
            .take_while(|byte| **byte == fence)
            .count();
    line[fence_end..].trim_end_matches('\r').to_string()
}

fn opening_body_offset(source: &str, start: usize) -> usize {
    source[start.min(source.len())..]
        .find('\n')
        .map(|offset| start + offset + 1)
        .unwrap_or(source.len())
}

pub(crate) fn span_at(source: &str, start: usize, end: usize) -> Span {
    let start = start.min(source.len());
    let end = end.min(source.len()).max(start);
    let line = source[..start]
        .bytes()
        .filter(|byte| *byte == b'\n')
        .count()
        + 1;
    let line_start = source[..start].rfind('\n').map_or(0, |offset| offset + 1);
    let column = source[line_start..start].chars().count() + 1;
    Span::new(start, end, line, column)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(source: &str) -> Document {
        parse_document("test.md", source).expect("valid Markdown")
    }

    #[test]
    fn parses_named_and_unnamed_fenced_blocks() {
        let document = parse(
            "text\n\n```python $hello\nprint('hello')\n```\n\n~~~python\nprint('docs')\n~~~\n",
        );
        assert_eq!(document.blocks.len(), 2);
        assert_eq!(document.blocks[0].id.as_deref(), Some("hello"));
        assert_eq!(document.blocks[0].language, "python");
        assert_eq!(document.blocks[1].role, BlockRole::Unnamed);
        assert_eq!(document.blocks[0].references.len(), 0);
    }

    #[test]
    fn handles_adjacent_empty_blocks_and_longer_fences() {
        let document = parse("```python $empty\n```\n````python $ticks\nvalue = ```\n````\n");
        assert_eq!(document.blocks.len(), 2);
        assert!(document.blocks[0].body.is_empty());
        assert_eq!(document.blocks[1].body, "value = ```\n");
    }

    #[test]
    fn parses_braced_ids_and_references() {
        let document = parse(
            "```python ${complex looping logic}\nvalue = 1\n```\n\n```py $main\n    @{complex looping logic}\n```\n",
        );
        assert_eq!(
            document.blocks[0].id.as_deref(),
            Some("complex looping logic")
        );
        assert_eq!(document.blocks[1].language, "python");
        assert_eq!(document.blocks[1].references[0].id, "complex looping logic");
        assert_eq!(document.blocks[1].references[0].indentation, "    ");
    }

    #[test]
    fn ignores_reference_like_text_that_is_not_a_line() {
        let document = parse(
            "```python $main\nprint('@{not-a-reference}')\n@decorator\ntext @{also-not}\n```\n",
        );
        assert!(document.blocks[0].references.is_empty());
    }

    #[test]
    fn handles_nested_containers_info_whitespace_and_unicode() {
        let document = parse(
            "> ````python $nested\n> value = \"π\"\n> ````\n\n```   PyTHON   $main\n@{nested}\n```\n",
        );
        assert_eq!(document.blocks.len(), 2);
        assert_eq!(document.blocks[0].language, "python");
        assert_eq!(document.blocks[0].body, "value = \"π\"\n");
        assert_eq!(document.blocks[0].span.line, 1);
        assert_eq!(document.blocks[0].span.column, 3);
        assert_eq!(document.blocks[1].raw_language, "PyTHON");
        assert_eq!(document.blocks[1].info, "   PyTHON   $main");
        assert_eq!(document.blocks[1].references[0].span.line, 6);
        assert_eq!(document.blocks[1].references[0].span.column, 1);
    }

    #[test]
    fn handles_crlf_reference_locations() {
        let source = "```python $main\r\n\r\n@{missing}\r\n```\r\n";
        let document = parse_document("test.md", source).expect("valid parse");
        assert_eq!(document.blocks[0].references[0].span.line, 3);
        assert_eq!(document.blocks[0].references[0].span.column, 1);
    }

    #[test]
    fn rejects_malformed_declarations_and_references() {
        let declaration = parse_document("test.md", "```python $[broken\ncode\n```\n");
        assert!(declaration.is_err());
        assert_eq!(
            declaration.unwrap_err().diagnostics()[0].code,
            DiagnosticCode::MalformedDeclaration
        );

        let reference = parse_document("test.md", "```python $main\n@{broken\n```\n");
        assert!(reference.is_err());
        assert_eq!(
            reference.unwrap_err().diagnostics()[0].code,
            DiagnosticCode::MalformedReference
        );
    }
}

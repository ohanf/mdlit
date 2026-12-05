use std::collections::{BTreeSet, HashMap, HashSet};

use crate::diagnostics::{Diagnostic, DiagnosticCode, LitError, Location, Span};
use crate::parse::{Block, BlockRole, Document, Reference, canonical_language};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationReport {
    pub warnings: Vec<Diagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolution {
    pub source: String,
    pub warnings: Vec<Diagnostic>,
}

/// One resolved output stream for a single language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageOutput {
    /// Canonical language tag (e.g. "python", "rust", "c").
    pub language: String,
    /// Canonical file extension including the dot (e.g. ".py", ".rs").
    pub suffix: String,
    /// The resolved, expanded source.
    pub source: String,
    /// Warnings produced during resolution.
    pub warnings: Vec<Diagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Key {
    language: String,
    id: String,
}

#[derive(Debug, Clone)]
struct LogicalBlock {
    key: Key,
    role: BlockRole,
    pieces: Vec<usize>,
    first_base: Option<usize>,
    base_count: usize,
    order: usize,
}

#[derive(Debug, Clone)]
struct ReferenceEdge {
    target: Option<usize>,
    reference: Reference,
}

struct Graph<'a> {
    document: &'a Document,
    blocks: Vec<LogicalBlock>,
    index: HashMap<Key, usize>,
    roots: HashMap<String, usize>,
    edges: Vec<Vec<ReferenceEdge>>,
    root_edges: HashMap<String, Vec<ReferenceEdge>>,
    topological_order: Vec<usize>,
}

#[derive(Debug, Clone, Copy)]
enum OutputEntry {
    Root(usize),
    Block(usize),
}

struct OutputPlan {
    entries: Vec<OutputEntry>,
    warnings: Vec<Diagnostic>,
}

#[derive(Default)]
struct ExpansionState {
    stack: Vec<usize>,
    once_uses: HashMap<usize, Reference>,
}

/// Validate all named blocks and references in a parsed document.
pub fn validate_document(document: &Document) -> Result<ValidationReport, LitError> {
    let graph = Graph::build(document)?;
    graph.validate_all()
}

/// Resolve one language into a complete source file.
pub fn emit_document(document: &Document, language: &str) -> Result<Resolution, LitError> {
    let graph = Graph::build(document)?;
    graph.emit(&canonical_language(language))
}

/// Plan and resolve all language-specific output streams from a parsed document.
/// Returns one `LanguageOutput` per language present in the document's named/root blocks.
pub fn plan_all_outputs(document: &Document) -> Result<Vec<LanguageOutput>, LitError> {
    let graph = Graph::build(document)?;
    let mut outputs = Vec::new();
    let target_languages: Vec<String> = if let Some(target) = document.config.language() {
        let canonical = canonical_language(target);
        if graph.languages().contains(&canonical) {
            vec![canonical]
        } else {
            Vec::new()
        }
    } else {
        graph.languages().into_iter().collect()
    };

    for language in target_languages {
        let resolution = graph.emit(&language)?;
        let suffix = document
            .config
            .extension_for(&language)
            .map(str::to_string)
            .unwrap_or_else(|| language_suffix(&language));
        outputs.push(LanguageOutput {
            language,
            suffix,
            source: resolution.source,
            warnings: resolution.warnings,
        });
    }
    Ok(outputs)
}

/// Return the canonical file suffix for a language tag.
/// Known languages get their standard suffix; unknown languages use `.{tag}`.
pub fn language_suffix(language: &str) -> String {
    match canonical_language(language).as_str() {
        "python" => ".py".to_string(),
        "rust" => ".rs".to_string(),
        "c" => ".c".to_string(),
        "javascript" => ".js".to_string(),
        "typescript" => ".ts".to_string(),
        _ => format!(".{}", language),
    }
}

/// Check if a language tag has a recognized built-in suffix mapping.
pub fn is_recognized_language(language: &str) -> bool {
    matches!(
        canonical_language(language).as_str(),
        "python" | "rust" | "c" | "javascript" | "typescript"
    )
}

/// Alias for [`is_recognized_language`].
pub fn is_known_language(language: &str) -> bool {
    is_recognized_language(language)
}

impl<'a> Graph<'a> {
    fn build(document: &'a Document) -> Result<Self, LitError> {
        let mut diagnostics = Vec::new();
        let mut blocks: Vec<LogicalBlock> = Vec::new();
        let mut index: HashMap<Key, usize> = HashMap::new();
        let mut roots: HashMap<String, usize> = HashMap::new();

        for (physical_index, block) in document.blocks.iter().enumerate() {
            match block.role {
                BlockRole::Unnamed => {}
                BlockRole::Root => {
                    if let Some(previous) = roots.insert(block.language.clone(), physical_index) {
                        let diagnostic = Diagnostic::error(
                            DiagnosticCode::DuplicateRoot,
                            format!(
                                "language `{}` has more than one `$[*]` root",
                                block.language
                            ),
                            &document.path,
                            block.span,
                        )
                        .with_related(
                            Location::new(document.path.clone(), document.blocks[previous].span),
                            "the first root is here",
                        );
                        diagnostics.push(diagnostic);
                    }
                }
                BlockRole::Normal | BlockRole::Once => {
                    let Some(id) = block.id.as_deref() else {
                        continue;
                    };
                    let key = Key {
                        language: block.language.clone(),
                        id: id.to_string(),
                    };
                    if let Some(group_index) = index.get(&key).copied() {
                        let group_role = blocks[group_index].role;
                        let group_base_count = blocks[group_index].base_count;
                        let group_first_base = blocks[group_index].first_base;
                        let group_first_piece = blocks[group_index].pieces[0];

                        if block.extension {
                            if group_role != block.role {
                                diagnostics.push(role_conflict(
                                    document,
                                    block,
                                    &blocks[group_index],
                                ));
                            }
                            let group = &mut blocks[group_index];
                            group.pieces.push(physical_index);
                            group.order = group.order.min(block.order);
                        } else if group_base_count != 0 {
                            if group_role == block.role {
                                diagnostics.push(
                                    Diagnostic::error(
                                        DiagnosticCode::DuplicateId,
                                        format!(
                                            "duplicate block ID `${}` for language `{}`",
                                            id, block.language
                                        ),
                                        &document.path,
                                        block.span,
                                    )
                                    .with_related(
                                        Location::new(
                                            document.path.clone(),
                                            document.blocks
                                                [group_first_base.unwrap_or(group_first_piece)]
                                            .span,
                                        ),
                                        "the first base declaration is here",
                                    ),
                                );
                            } else {
                                diagnostics.push(role_conflict(
                                    document,
                                    block,
                                    &blocks[group_index],
                                ));
                            }
                            let group = &mut blocks[group_index];
                            group.pieces.push(physical_index);
                            group.order = group.order.min(block.order);
                        } else {
                            if group_role != block.role {
                                diagnostics.push(role_conflict(
                                    document,
                                    block,
                                    &blocks[group_index],
                                ));
                            }
                            let group = &mut blocks[group_index];
                            group.base_count = 1;
                            group.first_base = Some(physical_index);
                            group.pieces.push(physical_index);
                            group.order = group.order.min(block.order);
                        }
                    } else {
                        let group_index = blocks.len();
                        index.insert(key.clone(), group_index);
                        blocks.push(LogicalBlock {
                            key,
                            role: block.role,
                            pieces: vec![physical_index],
                            first_base: (!block.extension).then_some(physical_index),
                            base_count: usize::from(!block.extension),
                            order: block.order,
                        });
                    }
                }
            }
        }

        for group in &blocks {
            if group.base_count == 0 {
                let piece = group.pieces[0];
                diagnostics.push(Diagnostic::error(
                    DiagnosticCode::MissingExtensionBase,
                    format!(
                        "extension `${}+` has no matching base declaration",
                        group.key.id
                    ),
                    &document.path,
                    document.blocks[piece].span,
                ));
            }
        }

        for group in &mut blocks {
            group
                .pieces
                .sort_by_key(|physical_index| document.blocks[*physical_index].order);
        }

        let mut edges: Vec<Vec<ReferenceEdge>> = (0..blocks.len()).map(|_| Vec::new()).collect();
        let mut root_edges: HashMap<String, Vec<ReferenceEdge>> = HashMap::new();

        for (group_index, group) in blocks.iter().enumerate() {
            for physical_index in &group.pieces {
                let block = &document.blocks[*physical_index];
                for reference in &block.references {
                    let target = resolve_target(&index, &group.key.language, reference);
                    edges[group_index].push(ReferenceEdge {
                        target,
                        reference: reference.clone(),
                    });
                }
            }
        }

        for (language, physical_index) in &roots {
            let block = &document.blocks[*physical_index];
            let mut references = Vec::new();
            for reference in &block.references {
                let target = resolve_target(&index, language, reference);
                references.push(ReferenceEdge {
                    target,
                    reference: reference.clone(),
                });
            }
            root_edges.insert(language.clone(), references);
        }

        let graph = Self {
            document,
            blocks,
            index,
            roots,
            edges,
            root_edges,
            topological_order: Vec::new(),
        };

        diagnostics.extend(graph.missing_reference_diagnostics());
        diagnostics.extend(graph.find_cycles());
        let topological_order = graph.stable_topological_order();
        let mut graph = graph;
        graph.topological_order = topological_order;

        if diagnostics.is_empty() {
            Ok(graph)
        } else {
            Err(LitError::new(diagnostics))
        }
    }

    fn validate_all(&self) -> Result<ValidationReport, LitError> {
        let mut warnings = self.document.warnings.clone();
        let mut errors = self.validate_once_references();

        for language in self.languages() {
            let plan = self.output_plan(&language, false)?;
            warnings.extend(plan.warnings);
            if !errors.is_empty() {
                continue;
            }

            let mut output_state = ExpansionState::default();
            for entry in plan.entries {
                let result = match entry {
                    OutputEntry::Root(physical_index) => {
                        self.expand_physical(physical_index, &mut output_state)
                    }
                    OutputEntry::Block(group_index) => {
                        self.expand_group(group_index, &mut output_state)
                    }
                };
                if let Err(error) = result {
                    errors.extend(error.into_diagnostics());
                    break;
                }
            }
            if !errors.is_empty() {
                continue;
            }

            // Check each logical block independently as well. This validates nested
            // references in rooted blocks that are outside the selected output closure.
            for (group_index, group) in self.blocks.iter().enumerate() {
                if group.key.language != language {
                    continue;
                }
                let mut state = ExpansionState::default();
                if let Err(error) = self.expand_group(group_index, &mut state) {
                    errors.extend(error.into_diagnostics());
                    break;
                }
            }
            if !errors.is_empty() {
                continue;
            }

            let mut roots: Vec<_> = self
                .roots
                .iter()
                .filter(|(root_language, _)| root_language.as_str() == language)
                .map(|(_, physical_index)| *physical_index)
                .collect();
            roots.sort_by_key(|physical_index| self.document.blocks[*physical_index].order);
            for physical_index in roots {
                let mut state = ExpansionState::default();
                if let Err(error) = self.expand_physical(physical_index, &mut state) {
                    errors.extend(error.into_diagnostics());
                    break;
                }
            }
        }

        if errors.is_empty() {
            Ok(ValidationReport { warnings })
        } else {
            Err(LitError::new(errors))
        }
    }

    fn emit(&self, language: &str) -> Result<Resolution, LitError> {
        let plan = self.output_plan(language, true)?;
        let mut state = ExpansionState::default();
        let mut source = String::new();

        for entry in plan.entries {
            let expanded = match entry {
                OutputEntry::Root(physical_index) => {
                    self.expand_physical(physical_index, &mut state)?
                }
                OutputEntry::Block(group_index) => self.expand_group(group_index, &mut state)?,
            };
            if !source.is_empty() && !source.ends_with('\n') && !expanded.is_empty() {
                source.push('\n');
            }
            source.push_str(&expanded);
        }

        let mut warnings = self.document.warnings.clone();
        warnings.extend(plan.warnings);

        Ok(Resolution { source, warnings })
    }

    fn languages(&self) -> BTreeSet<String> {
        let mut languages = BTreeSet::new();
        languages.extend(self.blocks.iter().map(|block| block.key.language.clone()));
        languages.extend(self.roots.keys().cloned());
        languages
    }

    fn output_plan(&self, language: &str, require_output: bool) -> Result<OutputPlan, LitError> {
        if let Some(root) = self.roots.get(language).copied() {
            let reachable = self.reachable_from_root(language);
            let mut warnings = Vec::new();
            if let Some(warning) = self.unrecognized_language_warning(language) {
                warnings.push(warning);
            }
            for (group_index, group) in self.blocks.iter().enumerate() {
                if group.key.language == language && !reachable.contains(&group_index) {
                    warnings.push(Diagnostic::warning(
                        DiagnosticCode::UnusedBlock,
                        format!(
                            "block `${}` is unreachable from the explicit `{}` root and will be skipped",
                            group.key.id, language
                        ),
                        &self.document.path,
                        self.group_span(group_index),
                    ));
                }
            }
            return Ok(OutputPlan {
                entries: vec![OutputEntry::Root(root)],
                warnings,
            });
        }

        let mut incoming = vec![false; self.blocks.len()];
        for (group_index, group) in self.blocks.iter().enumerate() {
            if group.key.language != language {
                continue;
            }
            for edge in &self.edges[group_index] {
                if let Some(target) = edge.target {
                    incoming[target] = true;
                }
            }
        }

        let mut entries: Vec<_> = self
            .blocks
            .iter()
            .enumerate()
            .filter(|(group_index, group)| {
                group.key.language == language
                    && group.role == BlockRole::Normal
                    && !incoming[*group_index]
            })
            .map(|(group_index, _)| OutputEntry::Block(group_index))
            .collect();
        entries.sort_by_key(|entry| match entry {
            OutputEntry::Block(group_index) => self.blocks[*group_index].order,
            OutputEntry::Root(_) => 0,
        });

        let mut reachable = HashSet::new();
        for entry in &entries {
            if let OutputEntry::Block(group_index) = entry {
                self.mark_reachable(*group_index, &mut reachable);
            }
        }
        let mut warnings = Vec::new();
        if let Some(warning) = self.unrecognized_language_warning(language) {
            warnings.push(warning);
        }
        for (group_index, group) in self.blocks.iter().enumerate() {
            if group.key.language == language
                && group.role == BlockRole::Once
                && !reachable.contains(&group_index)
            {
                warnings.push(Diagnostic::warning(
                    DiagnosticCode::UnusedBlock,
                    format!(
                        "include-once block `${}` is unused and will be skipped",
                        group.key.id
                    ),
                    &self.document.path,
                    self.group_span(group_index),
                ));
            }
        }

        if require_output && entries.is_empty() {
            let span = self
                .blocks
                .iter()
                .enumerate()
                .find(|(_, block)| block.key.language == language)
                .map(|(group_index, _)| self.group_span(group_index))
                .or_else(|| {
                    self.document
                        .blocks
                        .iter()
                        .find(|block| block.language == language)
                        .map(|block| block.span)
                })
                .unwrap_or_else(|| Span::new(0, 0, 1, 1));
            return Err(LitError::from_diagnostic(Diagnostic::error(
                DiagnosticCode::NoOutput,
                format!("no implicit output sections exist for language `{language}`"),
                &self.document.path,
                span,
            )));
        }

        Ok(OutputPlan { entries, warnings })
    }

    fn reachable_from_root(&self, language: &str) -> HashSet<usize> {
        let mut reachable = HashSet::new();
        if let Some(edges) = self.root_edges.get(language) {
            for edge in edges {
                if let Some(target) = edge.target {
                    self.mark_reachable(target, &mut reachable);
                }
            }
        }
        reachable
    }

    fn mark_reachable(&self, start: usize, reachable: &mut HashSet<usize>) {
        if !reachable.insert(start) {
            return;
        }
        for edge in &self.edges[start] {
            if let Some(target) = edge.target {
                self.mark_reachable(target, reachable);
            }
        }
    }

    fn missing_reference_diagnostics(&self) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        for (source, edges) in self.edges.iter().enumerate() {
            for edge in edges {
                if edge.target.is_some() {
                    continue;
                }
                let mut chain = self.path_to_group(source);
                chain.push(edge.reference.id.clone());
                diagnostics.push(reference_diagnostic(
                    self.document,
                    &self.index,
                    &self.blocks[source].key.language,
                    &edge.reference,
                    &chain,
                ));
            }
        }

        let mut roots: Vec<_> = self.roots.iter().collect();
        roots.sort_by_key(|(_, physical_index)| self.document.blocks[**physical_index].order);
        for (language, _) in roots {
            let root_label = "$[*]".to_string();
            for edge in self
                .root_edges
                .get(language)
                .into_iter()
                .flatten()
                .filter(|edge| edge.target.is_none())
            {
                diagnostics.push(reference_diagnostic(
                    self.document,
                    &self.index,
                    language,
                    &edge.reference,
                    &[root_label.clone(), edge.reference.id.clone()],
                ));
            }
        }
        diagnostics
    }

    fn path_to_group(&self, target: usize) -> Vec<String> {
        let language = &self.blocks[target].key.language;
        if self.roots.contains_key(language) {
            let mut path = vec!["$[*]".to_string()];
            let mut visited = HashSet::new();
            if let Some(edges) = self.root_edges.get(language) {
                for edge in edges {
                    let Some(next) = edge.target else {
                        continue;
                    };
                    if let Some(found) = self.find_group_path(next, target, &mut visited, &mut path)
                    {
                        return found;
                    }
                }
            }
        } else {
            let mut incoming = vec![false; self.blocks.len()];
            for edges in &self.edges {
                for edge in edges {
                    if let Some(next) = edge.target {
                        incoming[next] = true;
                    }
                }
            }
            for (group_index, group) in self.blocks.iter().enumerate() {
                if group.key.language != language.as_str()
                    || group.role != BlockRole::Normal
                    || incoming[group_index]
                {
                    continue;
                }
                let mut visited = HashSet::new();
                let mut path = Vec::new();
                if let Some(found) =
                    self.find_group_path(group_index, target, &mut visited, &mut path)
                {
                    return found;
                }
            }
        }
        vec![self.blocks[target].key.id.clone()]
    }

    fn find_group_path(
        &self,
        current: usize,
        target: usize,
        visited: &mut HashSet<usize>,
        path: &mut Vec<String>,
    ) -> Option<Vec<String>> {
        if !visited.insert(current) {
            return None;
        }
        path.push(self.blocks[current].key.id.clone());
        if current == target {
            return Some(path.clone());
        }
        for edge in &self.edges[current] {
            let Some(next) = edge.target else {
                continue;
            };
            if let Some(found) = self.find_group_path(next, target, visited, path) {
                return Some(found);
            }
        }
        path.pop();
        None
    }

    fn validate_once_references(&self) -> Vec<Diagnostic> {
        let mut occurrences = Vec::new();
        for edges in &self.edges {
            for edge in edges {
                if edge
                    .target
                    .is_some_and(|target| self.blocks[target].role.is_once())
                {
                    occurrences.push((edge.target.unwrap(), edge.reference.clone()));
                }
            }
        }
        for edges in self.root_edges.values() {
            for edge in edges {
                if edge
                    .target
                    .is_some_and(|target| self.blocks[target].role.is_once())
                {
                    occurrences.push((edge.target.unwrap(), edge.reference.clone()));
                }
            }
        }
        occurrences.sort_by_key(|(_, reference)| reference.span.start);

        let mut first_references = HashMap::new();
        let mut diagnostics = Vec::new();
        for (target, reference) in occurrences {
            if let Some(first_reference) = first_references.get(&target) {
                diagnostics.push(self.once_multiple_use_diagnostic(
                    target,
                    &reference,
                    first_reference,
                ));
            } else {
                first_references.insert(target, reference);
            }
        }
        diagnostics
    }

    fn once_multiple_use_diagnostic(
        &self,
        target: usize,
        reference: &Reference,
        first_reference: &Reference,
    ) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::OnceMultipleUse,
            format!(
                "include-once block `${}` is referenced more than once in one output",
                self.blocks[target].key.id
            ),
            &self.document.path,
            reference.span,
        )
        .with_related(
            Location::new(self.document.path.clone(), self.group_span(target)),
            "block declared as include-once here",
        )
        .with_related(
            Location::new(self.document.path.clone(), first_reference.span),
            "the first reachable reference is here",
        )
    }

    fn expand_group(
        &self,
        group_index: usize,
        state: &mut ExpansionState,
    ) -> Result<String, LitError> {
        if let Some(position) = state.stack.iter().position(|index| *index == group_index) {
            let mut chain: Vec<String> = state.stack[position..]
                .iter()
                .map(|index| self.blocks[*index].key.id.clone())
                .collect();
            chain.push(self.blocks[group_index].key.id.clone());
            return Err(LitError::from_diagnostic(Diagnostic::error(
                DiagnosticCode::Cycle,
                format!("reference cycle: {}", chain.join(" -> ")),
                &self.document.path,
                self.group_span(group_index),
            )));
        }

        state.stack.push(group_index);
        let mut output = String::new();
        for (piece_index, physical_index) in self.blocks[group_index].pieces.iter().enumerate() {
            if let Some(sep) = self.document.blocks[*physical_index]
                .sep
                .as_ref()
                .filter(|_| piece_index > 0)
            {
                output.push_str(sep);
            }
            output.push_str(&self.expand_physical(*physical_index, state)?);
        }
        state.stack.pop();
        Ok(output)
    }

    fn expand_physical(
        &self,
        physical_index: usize,
        state: &mut ExpansionState,
    ) -> Result<String, LitError> {
        let block = &self.document.blocks[physical_index];
        let mut output = String::new();
        let mut cursor = 0;
        for reference in &block.references {
            output.push_str(&block.body[cursor..reference.line_start]);

            let source_group_language = block.language.as_str();
            let key = Key {
                language: source_group_language.to_string(),
                id: reference.id.clone(),
            };
            let Some(target) = self.index.get(&key).copied() else {
                return Err(LitError::from_diagnostic(Diagnostic::error(
                    DiagnosticCode::MissingReference,
                    format!("reference `@{{{}}}` has no target", reference.id),
                    &self.document.path,
                    reference.span,
                )));
            };

            if self.blocks[target].role.is_once() {
                if let Some(first_reference) = state.once_uses.get(&target) {
                    return Err(LitError::from_diagnostic(
                        self.once_multiple_use_diagnostic(target, reference, first_reference),
                    ));
                }
                state.once_uses.insert(target, reference.clone());
            }

            let expanded = self.expand_group(target, state)?;
            output.push_str(&indent_expanded(&expanded, &reference.indentation));
            if !reference.line_ending.is_empty() && !expanded.ends_with('\n') {
                output.push_str(&reference.line_ending);
            }
            cursor = reference.line_end + reference.line_ending.len();
        }
        output.push_str(&block.body[cursor..]);
        Ok(output)
    }

    fn group_span(&self, group_index: usize) -> Span {
        let group = &self.blocks[group_index];
        let physical_index = group
            .first_base
            .or_else(|| group.pieces.first().copied())
            .unwrap_or(0);
        self.document.blocks[physical_index].span
    }

    fn language_span(&self, language: &str) -> Option<Span> {
        if let Some(&root) = self.roots.get(language) {
            return Some(self.document.blocks[root].span);
        }
        self.blocks
            .iter()
            .enumerate()
            .find(|(_, group)| group.key.language == language)
            .map(|(group_index, _)| self.group_span(group_index))
            .or_else(|| {
                self.document
                    .blocks
                    .iter()
                    .find(|block| block.language == language)
                    .map(|block| block.span)
            })
    }

    fn unrecognized_language_warning(&self, language: &str) -> Option<Diagnostic> {
        if language.is_empty()
            || is_recognized_language(language)
            || self.document.config.has_extension(language)
        {
            return None;
        }
        let span = self
            .language_span(language)
            .unwrap_or_else(|| Span::new(0, 0, 1, 1));
        Some(Diagnostic::warning(
            DiagnosticCode::UnrecognizedLanguage,
            format!("unrecognized language tag `{language}`; falling back to `.{language}` suffix"),
            &self.document.path,
            span,
        ))
    }

    fn find_cycles(&self) -> Vec<Diagnostic> {
        let mut colors = vec![0u8; self.blocks.len()];
        let mut stack = Vec::new();
        let mut diagnostics = Vec::new();
        for index in 0..self.blocks.len() {
            if colors[index] == 0 {
                self.visit_cycle(index, &mut colors, &mut stack, &mut diagnostics);
            }
        }
        diagnostics
    }

    fn visit_cycle(
        &self,
        index: usize,
        colors: &mut [u8],
        stack: &mut Vec<usize>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        colors[index] = 1;
        stack.push(index);
        for edge in &self.edges[index] {
            let Some(target) = edge.target else {
                continue;
            };
            match colors[target] {
                0 => self.visit_cycle(target, colors, stack, diagnostics),
                1 => {
                    let position = stack.iter().position(|item| *item == target).unwrap_or(0);
                    let mut chain: Vec<String> = stack[position..]
                        .iter()
                        .map(|item| self.blocks[*item].key.id.clone())
                        .collect();
                    chain.push(self.blocks[target].key.id.clone());
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::Cycle,
                        format!("reference cycle: {}", chain.join(" -> ")),
                        &self.document.path,
                        edge.reference.span,
                    ));
                }
                _ => {}
            }
        }
        stack.pop();
        colors[index] = 2;
    }

    /// Return dependencies before users without changing recursive placement.
    /// `edges[source]` points to blocks that source depends on, so indegree is
    /// counted on the source node. Source order breaks ties among ready nodes.
    fn stable_topological_order(&self) -> Vec<usize> {
        let mut indegree = vec![0usize; self.blocks.len()];
        let mut dependents: Vec<Vec<usize>> = (0..self.blocks.len()).map(|_| Vec::new()).collect();
        let mut unique_edges = HashSet::new();
        for (source, edges) in self.edges.iter().enumerate() {
            for edge in edges {
                let Some(target) = edge.target else {
                    continue;
                };
                if unique_edges.insert((source, target)) {
                    indegree[source] += 1;
                    dependents[target].push(source);
                }
            }
        }

        let mut order = Vec::new();
        let mut ready = Vec::new();
        for (index, degree) in indegree.iter().enumerate() {
            if *degree == 0 {
                ready.push(index);
            }
        }
        ready.sort_by_key(|index| (self.blocks[*index].order, *index));

        while !ready.is_empty() {
            let current = ready.remove(0);
            order.push(current);
            for dependent in &dependents[current] {
                indegree[*dependent] -= 1;
                if indegree[*dependent] == 0 {
                    ready.push(*dependent);
                }
            }
            ready.sort_by_key(|index| (self.blocks[*index].order, *index));
        }
        order
    }
}

fn role_conflict(document: &Document, block: &Block, group: &LogicalBlock) -> Diagnostic {
    let previous = group
        .first_base
        .or_else(|| group.pieces.first().copied())
        .unwrap_or(0);
    Diagnostic::error(
        DiagnosticCode::RoleConflict,
        format!(
            "block `${}` changes role between normal and include-once declarations",
            block.id.as_deref().unwrap_or("<unknown>")
        ),
        &document.path,
        block.span,
    )
    .with_related(
        Location::new(document.path.clone(), document.blocks[previous].span),
        "the earlier declaration is here",
    )
}

fn resolve_target(
    index: &HashMap<Key, usize>,
    language: &str,
    reference: &Reference,
) -> Option<usize> {
    index
        .get(&Key {
            language: language.to_string(),
            id: reference.id.clone(),
        })
        .copied()
}

fn reference_diagnostic(
    document: &Document,
    index: &HashMap<Key, usize>,
    language: &str,
    reference: &Reference,
    chain: &[String],
) -> Diagnostic {
    let has_other_language = index.keys().any(|key| key.id == reference.id);
    let (code, message) = if has_other_language {
        (
            DiagnosticCode::LanguageMismatch,
            format!(
                "reference `@{{{}}}` targets a block in a different language",
                reference.id
            ),
        )
    } else {
        (
            DiagnosticCode::MissingReference,
            format!(
                "reference `@{{{}}}` has no target in language `{language}`",
                reference.id
            ),
        )
    };
    let message = format!("{message} (reference chain: {})", chain.join(" -> "));
    Diagnostic::error(code, message, &document.path, reference.span)
}

fn indent_expanded(expanded: &str, indentation: &str) -> String {
    if expanded.is_empty() || indentation.is_empty() {
        return expanded.to_string();
    }

    let mut output = String::with_capacity(expanded.len() + indentation.len());
    for segment in expanded.split_inclusive('\n') {
        let content = segment.strip_suffix('\n').unwrap_or(segment);
        let content = content.strip_suffix('\r').unwrap_or(content);
        if !content.is_empty() {
            output.push_str(indentation);
        }
        output.push_str(segment);
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_document;

    fn emit(source: &str, language: &str) -> Resolution {
        let document = parse_document("test.md", source).expect("valid parse");
        emit_document(&document, language).expect("valid resolution")
    }

    #[test]
    fn expands_rootless_sections_at_reference_sites() {
        let result = emit(
            "```python $imports\nfrom operator import add\n```\n\n```python $main\n@{imports}\n\nprint(add(2, 3))\n```\n",
            "python",
        );
        assert_eq!(
            result.source,
            "from operator import add\n\nprint(add(2, 3))\n"
        );
    }

    #[test]
    fn applies_reference_indentation_to_non_empty_lines() {
        let result = emit(
            "```python $body\nfirst\nsecond\n```\n\n```python $main\nif True:\n    @{body}\n```\n",
            "python",
        );
        assert_eq!(result.source, "if True:\n    first\n    second\n");
    }

    #[test]
    fn allows_late_dependencies_and_braced_ids() {
        let result = emit(
            "```python $main\n@{a block}\n```\n\n```python ${a block}\nvalue = 1\n```\n",
            "python",
        );
        assert_eq!(result.source, "value = 1\n");
    }

    #[test]
    fn keeps_source_order_for_independent_outputs_and_topologically_checks_dependencies() {
        let document = parse_document(
            "test.md",
            "```python $main\n@{late}\n```\n\n```python $independent\nindependent = True\n```\n\n```python $late\nlate = True\n```\n",
        )
        .expect("valid parse");
        let graph = Graph::build(&document).expect("valid graph");
        let topological_ids: Vec<_> = graph
            .topological_order
            .iter()
            .map(|index| graph.blocks[*index].key.id.as_str())
            .collect();
        assert!(
            topological_ids.iter().position(|id| *id == "late")
                < topological_ids.iter().position(|id| *id == "main")
        );
        assert_eq!(
            emit_document(&document, "python")
                .expect("valid resolution")
                .source,
            "late = True\nindependent = True\n"
        );
    }

    #[test]
    fn rejects_missing_targets_duplicate_ids_and_cycles() {
        for source in [
            "```python $main\n@{missing}\n```\n",
            "```python $same\na = 1\n```\n```python $same\na = 2\n```\n",
            "```python $a\n@{b}\n```\n```python $b\n@{a}\n```\n",
        ] {
            let document = parse_document("test.md", source);
            if let Ok(document) = document {
                assert!(emit_document(&document, "python").is_err());
            } else {
                assert!(document.is_err());
            }
        }
    }

    #[test]
    fn supports_roots_extensions_and_once_macros() {
        let result = emit(
            "```python $[imports]\nfrom operator import add\n```\n\n```python $main\n@{imports}\nprint(add(1, 2))\n```\n\n```python $[*]\n@{main}\n```\n",
            "python",
        );
        assert_eq!(
            result.source,
            "from operator import add\nprint(add(1, 2))\n"
        );

        let extension = emit(
            "```python $part+\nsecond\n```\n\n```python $part\nfirst\n```\n",
            "python",
        );
        assert_eq!(extension.source, "second\nfirst\n");
    }

    #[test]
    fn expands_nested_once_macros_and_aggregates_once_extensions() {
        let nested = emit(
            "```python $[imports]\nimport math\n```\n\n```python $helper\n@{imports}\ndef value():\n    return math.sqrt(9)\n```\n\n```python $main\n@{helper}\nprint(value())\n```\n",
            "python",
        );
        assert_eq!(
            nested.source,
            "import math\ndef value():\n    return math.sqrt(9)\nprint(value())\n"
        );

        let extension = emit(
            "```python $[part]+\nsecond = True\n```\n\n```python $[part]\nfirst = True\n```\n\n```python $main\n@{part}\n```\n",
            "python",
        );
        assert_eq!(extension.source, "second = True\nfirst = True\n");
    }

    #[test]
    fn check_validates_once_references_outside_an_explicit_root() {
        let document = parse_document(
            "test.md",
            "```python $[shared]\nshared = True\n```\n\n```python $outside\n@{shared}\n@{shared}\n```\n\n```python $[*]\nprint('root')\n```\n",
        )
        .expect("valid parse");
        let error = validate_document(&document).unwrap_err();
        assert_eq!(error.diagnostics()[0].code, DiagnosticCode::OnceMultipleUse);
        assert!(emit_document(&document, "python").is_ok());
    }

    #[test]
    fn rejects_invalid_extension_shapes() {
        for source in [
            "```python $part+\nvalue = 1\n```\n",
            "```python $part\nfirst = True\n```\n\n```python $part\nsecond = True\n```\n",
            "```python $part\nfirst = True\n```\n\n```python $[part]+\nsecond = True\n```\n",
        ] {
            let document = parse_document("test.md", source).expect("valid parse");
            assert!(emit_document(&document, "python").is_err());
        }
    }

    #[test]
    fn supports_independent_language_roots() {
        let document = parse_document(
            "test.md",
            "```python $[*]\nprint('python')\n```\n\n```rust $rust_main\nlet value = 1;\n```\n",
        )
        .expect("valid parse");
        assert_eq!(
            emit_document(&document, "python")
                .expect("valid Python resolution")
                .source,
            "print('python')\n"
        );
        assert_eq!(
            emit_document(&document, "rust")
                .expect("valid Rust resolution")
                .source,
            "let value = 1;\n"
        );
    }

    #[test]
    fn reports_missing_reference_chains() {
        let document = parse_document(
            "test.md",
            "```python $main\n@{helper}\n```\n\n```python $helper\n@{missing}\n```\n",
        )
        .expect("valid parse");
        let error = emit_document(&document, "python").unwrap_err();
        assert!(
            error.diagnostics()[0]
                .message
                .contains("reference chain: main -> helper -> missing")
        );
    }

    #[test]
    fn rejects_repeated_once_references_with_both_locations() {
        let document = parse_document(
            "test.md",
            "```python $[one]\nvalue = 1\n```\n\n```python $main\n@{one}\n@{one}\n```\n",
        )
        .expect("valid parse");
        let error = emit_document(&document, "python").unwrap_err();
        assert_eq!(error.diagnostics()[0].related.len(), 2);
        assert_eq!(
            error.diagnostics()[0].related[0].message,
            "block declared as include-once here"
        );
        assert_eq!(
            error.diagnostics()[0].related[1].message,
            "the first reachable reference is here"
        );
    }

    #[test]
    fn ignores_unreachable_rooted_blocks_with_a_warning() {
        let document = parse_document(
            "test.md",
            "```python $unused\nvalue = 1\n```\n\n```python $[*]\nprint('ok')\n```\n",
        )
        .expect("valid parse");
        let result = emit_document(&document, "python").expect("valid resolution");
        assert_eq!(result.source, "print('ok')\n");
        assert_eq!(result.warnings.len(), 1);
    }
    #[test]
    fn plan_all_outputs_single_language() {
        let document =
            crate::parse::parse_document("test.md", "```python $[*]\nprint('test')\n```\n")
                .expect("valid parse");
        let outputs = super::plan_all_outputs(&document).expect("valid plan");
        assert_eq!(outputs.len(), 1);
        assert_eq!(outputs[0].language, "python");
        assert_eq!(outputs[0].suffix, ".py");
        assert_eq!(outputs[0].source, "print('test')\n");
    }

    #[test]
    fn plan_all_outputs_multi_language() {
        let document = crate::parse::parse_document(
            "test.md",
            "```python $[*]\nprint('python')\n```\n\n```rust $[*]\nfn main() {}\n```\n",
        )
        .expect("valid parse");
        let mut outputs = super::plan_all_outputs(&document).expect("valid plan");
        outputs.sort_by(|a, b| a.language.cmp(&b.language));

        assert_eq!(outputs.len(), 2);
        assert_eq!(outputs[0].language, "python");
        assert_eq!(outputs[0].suffix, ".py");
        assert_eq!(outputs[1].language, "rust");
        assert_eq!(outputs[1].suffix, ".rs");
    }

    #[test]
    fn plan_all_outputs_unknown_language() {
        let document = crate::parse::parse_document("test.md", "```lua $main\nprint('lua')\n```\n")
            .expect("valid parse");
        let outputs = super::plan_all_outputs(&document).expect("valid plan");
        assert_eq!(outputs.len(), 1);
        assert_eq!(outputs[0].language, "lua");
        assert_eq!(outputs[0].suffix, ".lua");
        assert_eq!(outputs[0].source, "print('lua')\n");
        assert_eq!(outputs[0].warnings.len(), 1);
        assert_eq!(
            outputs[0].warnings[0].code,
            crate::DiagnosticCode::UnrecognizedLanguage
        );
    }

    #[test]
    fn language_suffix_known_and_unknown() {
        assert_eq!(super::language_suffix("python"), ".py");
        assert_eq!(super::language_suffix("rust"), ".rs");
        assert_eq!(super::language_suffix("c"), ".c");
        assert_eq!(super::language_suffix("javascript"), ".js");
        assert_eq!(super::language_suffix("typescript"), ".ts");
        assert_eq!(super::language_suffix("lua"), ".lua");
        assert_eq!(super::language_suffix("unknown"), ".unknown");
    }

    #[test]
    fn supports_inline_toml_declarations_and_separators() {
        let source = r#"
```python { id = "imports", once = true }
import sys
```

```python { id = "main" }
@{imports}
def main():
    pass
```

```python { id = "main", append = true, sep = "\n\n" }
if __name__ == '__main__':
    main()
```
"#;
        let resolution = emit(source, "python");
        assert_eq!(
            resolution.source,
            "import sys\ndef main():\n    pass\n\n\nif __name__ == '__main__':\n    main()\n"
        );
    }

    #[test]
    fn supports_mixed_compact_and_toml_markup() {
        let source = r#"
```python $header
# Header piece
```

```python { id = "content" }
@{header}
base
```

```python $content+
appended_compact
```

```python { id = "content", append = true, sep = "\n# separator\n" }
appended_toml
```

```python { id = "*" }
@{content}
```
"#;
        let resolution = emit(source, "python");
        assert_eq!(
            resolution.source,
            "# Header piece\nbase\nappended_compact\n\n# separator\nappended_toml\n"
        );
    }

    #[test]
    fn supports_chained_and_custom_separators() {
        let source = r#"
```python { id = "chain" }
part1
```

```python { id = "chain", append = true, sep = "\n\n" }
part2
```

```python { id = "chain", append = true }
part3
```

```python { id = "chain", append = true, sep = "\n---\n" }
part4
```
"#;
        let resolution = emit(source, "python");
        assert_eq!(resolution.source, "part1\n\n\npart2\npart3\n\n---\npart4\n");
    }
}

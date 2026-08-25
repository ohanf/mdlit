# Implementation Tasks

This file turns `plan.md` into an implementation sequence. Earlier tasks are
intentionally concrete because they establish the language contract. Later tasks stay
shorter and should be split again after the core emitter is working.

## Working rules

- Add or update a fixture before changing resolver behavior.
- Keep generated code out of the repository unless a fixture explicitly stores expected
  output.
- Keep parsing, graph resolution, and code emission separate from code execution.
- `stdout` is generated source only. Diagnostics and warnings go to `stderr`.
- After each task, run the relevant `just` recipe, unit tests, and the smallest
  end-to-end command.
- Keep common repository operations in the root `Justfile`; do not make contributors
  memorize long Cargo command lines.
- Do not start PyO3, pytest, cross-file references, or Rust/Cargo integration until
  the local Python `check`/`emit` loop is stable.

## Phase 1 — Basic check/emit vertical slice

The first milestone intentionally supports only one language, ordinary `$id` blocks,
full-line `@{id}` references, and rootless implicit output sections. It does not wait
for `$[*]`, once macros, extensions, or pytest.

### 1. Establish the first executable fixtures

- [ ] Add `examples/basic.md` containing:
  - a Python helper block declared as `$imports`;
  - a block declared as `$main` that references it with `@{imports}`;
  - an unreferenced block that should be the implicit output section.
- [ ] Add an expected generated-source fixture, for example
  `tests/fixtures/basic.py`, showing dependency expansion and output order.
- [ ] Add invalid fixtures for a missing reference, a duplicate plain ID, and a
  reference cycle.
- [ ] Write down the first CLI contract:

  ```text
  lit check FILE
  lit emit FILE --language python
  lit emit FILE --language python | python
  ```

  Require `--language` initially, even though Python is the first backend.
- [ ] Define expected exit status and `stderr` behavior for each invalid fixture.

**Done when:** a reviewer can understand the initial semantics from fixtures alone.

### 2. Bootstrap the Rust workspace

- [ ] Create a Cargo workspace with `crates/lit-core` and `crates/lit-cli`.
- [ ] Make `lit-core` a library and `lit-cli` the binary package exposing the `lit`
  command.
- [ ] Add a root `Justfile` with at least `fmt`, `fmt-check`, `check`, `test`, `lint`,
  and `ci` recipes. Make `ci` run formatting checks, compilation, tests, and linting.
- [ ] Add a CLI integration-test location that can invoke the binary against temporary
  Markdown files.
- [ ] Add `pulldown-cmark` as the Markdown dependency; the Rust module is imported as
  `pulldown_cmark`.
- [ ] Keep other dependencies minimal. Do not make a regex scanner the long-term
  parser.

**Done when:** an empty `check`/`emit` command builds and the workspace test command
runs from a clean checkout.

### 3. Parse fenced Markdown blocks

Implement the smallest useful front end in `lit-core` using pulldown-cmark's event
stream.

- [ ] Construct the parser with `Parser::new_ext` and the selected GitHub/CommonMark
  extension options.
- [ ] Use `into_offset_iter()` so each relevant event retains a source byte range for
  later line/column diagnostics.
- [ ] Parse fenced code blocks and retain, for each block:
  - raw info string;
  - first language token;
  - body text with line boundaries;
  - source line/column or byte span;
  - source-order index.
- [ ] Support both backtick and tilde fences supported by the chosen Markdown parser.
- [ ] Preserve unnamed fenced blocks in the document model, but mark them
  non-emitting.
- [ ] Do not implement a Markdown serializer or round-trip test. Source spans are for
  diagnostics, not for reproducing the input.
- [ ] Add parser tests for ordinary prose, adjacent fences, empty blocks, and code that
  contains backticks internally.

**Done when:** the parser can identify the blocks in `basic.md` without inspecting
Markdown with ad hoc regular expressions.

### 4. Parse basic declarations and references

- [ ] Represent a basic named block with canonical ID, language, body, span, and order.
- [ ] Parse `python $name` and `python ${name with spaces}`; store the canonical name
  without `$` or braces.
- [ ] Treat a fence with no `$` ID as render-only/non-emitting.
- [ ] Reject empty or malformed basic IDs and plain duplicate IDs with source locations.
- [ ] Recognize a reference only when a line consists of optional indentation,
  `@{id}`, and optional trailing whitespace.
- [ ] Keep the reference span and indentation. Do not resolve references inside prose,
  arbitrary inline code, or non-line-only text.
- [ ] Canonicalize the initial Python aliases chosen by the implementation; record the
  raw language token for diagnostics.
- [ ] Add unit tests for braced reference names with spaces, whitespace, repeated
  references, and reference-like text that is not a complete reference line.

**Done when:** the intermediate representation distinguishes declarations, reference
occurrences, and ordinary Markdown code fences.

### 5. Implement the basic local resolver

Use a graph plus recursive expansion rather than concatenating blocks in source order.

- [ ] Index named blocks by canonical `(language, id)`.
- [ ] Create a dependency edge for every reference and reject missing targets and
  cross-language targets.
- [ ] Detect cycles with a DFS active stack and report the complete ID chain.
- [ ] Define rootless output sections as named blocks that are not referenced by another
  named block in the selected language.
- [ ] Recursively expand each output section. Replace each reference line with the
  referenced body and apply the reference line's indentation to each non-empty
  expanded line.
- [ ] Do not emit a referenced dependency as a separate block. Emit each implicit
  output section once, in source order; expansion determines dependency placement.
- [ ] Memoize unindented expansion only if it does not lose source locations or alter
  repeatable macro behavior. Ordinary macros may expand at every reference.
- [ ] Buffer the complete result in memory before returning it, so later CLI code cannot
  write partial source after a resolution error.

**Done when:** the basic fixture produces the expected Python source, including a
helper that appears at the reference site, and all invalid fixtures fail before source
emission.

### 6. Implement `check`

- [ ] Read one Markdown file and parse all fenced blocks.
- [ ] Validate every named block and every reference in the document without executing
  generated code.
- [ ] Report missing IDs, duplicate IDs, cycles, malformed declarations, and language
  mismatches with `path:line:column` locations.
- [ ] Keep success output empty or deliberately terse; send diagnostics to `stderr`.
- [ ] Add CLI tests for success, each invalid fixture, unreadable files, and invalid
  command arguments.

**Done when:** `lit check examples/basic.md` succeeds and every invalid fixture returns
non-zero with a useful location.

### 7. Implement `emit`

- [ ] Accept `FILE --language LANGUAGE`.
- [ ] Run the same parse and graph validation used by `check` before writing anything.
- [ ] Emit only generated source on `stdout`; send errors to `stderr` and return
  non-zero without partial source.
- [ ] Emit rootless sections using the basic resolver's source-order policy.
- [ ] Add golden-output tests comparing exact bytes, including final newline behavior.
- [ ] Add an integration test equivalent to:

  ```text
  lit emit examples/basic.md --language python | python
  ```

**Done when:** the first vertical slice can validate, emit, pipe to Python, and save
its output with shell redirection.

## Phase 2 — Freeze and extend local semantics

Do not add these features until Phase 1 fixtures and command behavior are reliable.
Each feature must add valid, invalid, and interaction fixtures.

### 8. Make ordering deterministic

- [ ] Formalize graph direction and stable topological ordering.
- [ ] Use source order as the tie-breaker among eligible independent sections or
  dependencies.
- [ ] Verify that recursive macro placement remains intact; a global topological
  concatenation must not replace inline expansion.
- [ ] Add fixtures where a dependency appears later in the Markdown than its use.

### 9. Add the optional `$[*]` root

- [ ] Parse one root marker per selected language.
- [ ] Emit only the root's reachable macro closure when it exists.
- [ ] Warn and skip named blocks outside that closure.
- [ ] Reject root extensions and multiple roots for one language.
- [ ] Preserve rootless implicit-section behavior when no root is present.

### 10. Add single-use macros (`$[id]`)

- [ ] Parse `$[id]` and its extension form `$[id]+`.
- [ ] Keep references in the existing `@{id}` form.
- [ ] Count references for each single-use macro, including references inside nested
  macros and extension pieces. `check` should validate the whole document; `emit`
  should validate its selected output closure before writing.
- [ ] Make a second reference in the validated scope a hard error; report both source
  locations and never silently skip the later use.
- [ ] Warn and skip an unreferenced single-use macro in rootless output.
- [ ] Test first-use placement, nested use, duplicate use, cycles, and mixed roots.

### 11. Add extending macros

- [ ] Parse `$name+` and `${name}+` as extension pieces; `+` is not part of the ID.
- [ ] Require one matching base declaration and matching language/role.
- [ ] Aggregate base and extension bodies in physical source order before resolving
  references.
- [ ] Reject plain duplicate bases, missing bases, conflicting once/root roles, and
  root extensions.
- [ ] Ensure references target the aggregated logical block, not individual pieces.

### 12. Improve diagnostics and warnings

- [ ] Introduce stable diagnostic categories/codes for parse errors, graph errors,
  warnings, and CLI failures.
- [ ] Include reference chains for missing IDs and cycles.
- [ ] Make unused-block warnings deterministic and test their `stderr` output.
- [ ] Add an opt-in strict-warning/deny-warning mode only after ordinary warning
  behavior is stable.
- [ ] Retain source spans for future generated-line mapping, but do not block emission
  on traceback remapping.

### 13. Complete Markdown and language handling

- [ ] Add parser fixtures for nested Markdown containers, varying fence lengths, CRLF,
  Unicode text, and info-string whitespace.
- [ ] Confirm that the selected parser's block spans and code bodies match the behavior
  needed from GitHub-style Markdown.
- [ ] Support the initial Python language aliases and reject unsupported emit languages
  clearly.
- [ ] Test documents containing multiple languages; emit one selected language per
  invocation.

**Phase 2 exit condition:** the local syntax is documented by fixtures and the emitter
handles roots, recursive macros, single-use macros, extensions, ordering, warnings,
and mixed-language documents deterministically.

## Phase 3 — Python workflow and packaging

These tasks should remain small until the local emitter is proven.

### 14. Document the Python workflow

- [ ] Add examples showing normal pytest functions, helper macros, roots, and extensions.
- [ ] Document that GitHub/VS Code display source Markdown and do not expand `@{...}`.
- [ ] Document the security boundary: emitting is not execution; piping to Python runs
  arbitrary generated code in the caller's environment.

### 15. Add an optional Python `run` convenience command

- [ ] Wrap `emit` with an explicitly selected interpreter and working directory.
- [ ] Forward process status and streams; add timeout/debug-file behavior only if needed.
- [ ] Leave traceback-to-Markdown mapping as a later feature.

### 16. Build the pytest integration

- [ ] Define opt-in `.md` collection patterns.
- [ ] Generate one ordinary Python module per Markdown test file from its root or
  implicit output sections.
- [ ] Preserve normal pytest discovery, fixtures, and module behavior.
- [ ] Start with generated-file runtime locations; add Markdown mapping later.
- [ ] Add PyO3 bindings only around the stable core API and package the thin Python
  pytest shim separately.

**Phase 3 exit condition:** a clean environment can install the package and run a
Markdown pytest module using normal pytest conventions.

## Phase 4 — Future language and project integration

Keep these tasks intentionally high-level. Split them after Python exposes real shared
requirements.

### 17. Cross-file references

- [ ] Specify and fixture `#{file-name}@{foreign-id}`.
- [ ] Define relative-path resolution, quoting, path safety, language matching, cache
  scope, and cross-file cycle diagnostics.
- [ ] Extend the dependency graph across documents without changing local syntax.

### 18. Rust backend

- [ ] Emit Rust source using the established macro, root, extension, and ordering model.
- [ ] Add `rustfmt`/`cargo check` validation fixtures.
- [ ] Resolve any Rust-specific indentation or source-location issues from real examples.

### 19. Cargo integration

- [ ] Provide a `build.rs`/`OUT_DIR` integration that watches Markdown inputs.
- [ ] Generate ordinary Rust modules or test code without checked-in generated files.
- [ ] Add `cargo test` end-to-end coverage before considering a Cargo subcommand.

### 20. Hardening and release work

- [ ] Add performance measurements for large documents and deeply recursive graphs.
- [ ] Add fuzz/property tests for declaration and reference parsing where useful.
- [ ] Define compatibility policy for Markdown parser, Python, pytest, and Rust versions.
- [ ] Add generated-source debugging and, only when justified, source-map traceback
  translation.

## Definition of done for the first usable release

- [ ] `check` validates a Markdown document without executing code.
- [ ] `emit --language python` produces a complete source file on `stdout`.
- [ ] Recursive references, optional roots, single-use macros, and extensions have
  deterministic tested behavior.
- [ ] Parse and graph failures identify Markdown locations.
- [ ] GitHub/VS Code can display the original Markdown without preprocessing.
- [ ] No generated documentation or implicit repository artifacts are required.

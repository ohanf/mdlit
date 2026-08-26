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

- [x] Add `examples/basic.md` containing:
  - a Python helper block declared as `$imports`;
  - a block declared as `$main` that references it with `@{imports}`;
  - an unreferenced block that should be the implicit output section.
- [x] Add an expected generated-source fixture, for example
  `tests/fixtures/expected/basic.py`, showing dependency expansion and output order.
- [x] Add invalid fixtures for a missing reference, a duplicate plain ID, and a
  reference cycle.
- [x] Write down the first CLI contract:

  ```text
  lit check FILE
  lit emit FILE --language python
  lit emit FILE --language python | python
  ```

  Require `--language` initially, even though Python is the first backend.
- [x] Define expected exit status and `stderr` behavior for each invalid fixture.

**Done when:** a reviewer can understand the initial semantics from fixtures alone.

### 2. Bootstrap the Rust workspace

- [x] Create a Cargo workspace with `crates/lit-core` and `crates/lit-cli`.
- [x] Make `lit-core` a library and `lit-cli` the binary package exposing the `lit`
  command.
- [x] Add a root `Justfile` with at least `fmt`, `fmt-check`, `check`, `test`, `lint`,
  and `ci` recipes. Make `ci` run formatting checks, compilation, tests, and linting.
- [x] Add a CLI integration-test location that can invoke the binary against temporary
  Markdown files.
- [x] Add `pulldown-cmark` as the Markdown dependency; the Rust module is imported as
  `pulldown_cmark`.
- [x] Keep other dependencies minimal. Do not make a regex scanner the long-term
  parser.

**Done when:** an empty `check`/`emit` command builds and the workspace test command
runs from a clean checkout.

### 3. Parse fenced Markdown blocks

Implement the smallest useful front end in `lit-core` using pulldown-cmark's event
stream.

- [x] Construct the parser with `Parser::new_ext` and the selected GitHub/CommonMark
  extension options.
- [x] Use `into_offset_iter()` so each relevant event retains a source byte range for
  later line/column diagnostics.
- [x] Parse fenced code blocks and retain, for each block:
  - raw info string;
  - first language token;
  - body text with line boundaries;
  - source line/column or byte span;
  - source-order index.
- [x] Support both backtick and tilde fences supported by the chosen Markdown parser.
- [x] Preserve unnamed fenced blocks in the document model, but mark them
  non-emitting.
- [x] Do not implement a Markdown serializer or round-trip test. Source spans are for
  diagnostics, not for reproducing the input.
- [x] Add parser tests for ordinary prose, adjacent fences, empty blocks, and code that
  contains backticks internally.

**Done when:** the parser can identify the blocks in `basic.md` without inspecting
Markdown with ad hoc regular expressions.

### 4. Parse basic declarations and references

- [x] Represent a basic named block with canonical ID, language, body, span, and order.
- [x] Parse `python $name` and `python ${name with spaces}`; store the canonical name
  without `$` or braces.
- [x] Treat a fence with no `$` ID as render-only/non-emitting.
- [x] Reject empty or malformed basic IDs and plain duplicate IDs with source locations.
- [x] Recognize a reference only when a line consists of optional indentation,
  `@{id}`, and optional trailing whitespace.
- [x] Keep the reference span and indentation. Do not resolve references inside prose,
  arbitrary inline code, or non-line-only text.
- [x] Canonicalize the initial Python aliases chosen by the implementation; record the
  raw language token for diagnostics.
- [x] Add unit tests for braced reference names with spaces, whitespace, repeated
  references, and reference-like text that is not a complete reference line.

**Done when:** the intermediate representation distinguishes declarations, reference
occurrences, and ordinary Markdown code fences.

### 5. Implement the basic local resolver

Use a graph plus recursive expansion rather than concatenating blocks in source order.

- [x] Index named blocks by canonical `(language, id)`.
- [x] Create a dependency edge for every reference and reject missing targets and
  cross-language targets.
- [x] Detect cycles with a DFS active stack and report the complete ID chain.
- [x] Define rootless output sections as named blocks that are not referenced by another
  named block in the selected language.
- [x] Recursively expand each output section. Replace each reference line with the
  referenced body and apply the reference line's indentation to each non-empty
  expanded line.
- [x] Do not emit a referenced dependency as a separate block. Emit each implicit
  output section once, in source order; expansion determines dependency placement.
- [x] Memoize unindented expansion only if it does not lose source locations or alter
  repeatable macro behavior. Ordinary macros may expand at every reference.
- [x] Buffer the complete result in memory before returning it, so later CLI code cannot
  write partial source after a resolution error.

**Done when:** the basic fixture produces the expected Python source, including a
helper that appears at the reference site, and all invalid fixtures fail before source
emission.

### 6. Implement `check`

- [x] Read one Markdown file and parse all fenced blocks.
- [x] Validate every named block and every reference in the document without executing
  generated code.
- [x] Report missing IDs, duplicate IDs, cycles, malformed declarations, and language
  mismatches with `path:line:column` locations.
- [x] Keep success output empty or deliberately terse; send diagnostics to `stderr`.
- [x] Add CLI tests for success, each invalid fixture, unreadable files, and invalid
  command arguments.

**Done when:** `lit check examples/basic.md` succeeds and every invalid fixture returns
non-zero with a useful location.

### 7. Implement `emit`

- [x] Accept `FILE --language LANGUAGE`.
- [x] Run the same parse and graph validation used by `check` before writing anything.
- [x] Emit only generated source on `stdout`; send errors to `stderr` and return
  non-zero without partial source.
- [x] Emit rootless sections using the basic resolver's source-order policy.
- [x] Add golden-output tests comparing exact bytes, including final newline behavior.
- [x] Add an integration test equivalent to:

  ```text
  lit emit examples/basic.md --language python | python
  ```

**Done when:** the first vertical slice can validate, emit, pipe to Python, and save
its output with shell redirection.

## Phase 2 — Freeze and extend local semantics

Do not add these features until Phase 1 fixtures and command behavior are reliable.
Each feature must add valid, invalid, and interaction fixtures.

### 8. Make ordering deterministic

- [x] Formalize graph direction and stable topological ordering.
- [x] Use source order as the tie-breaker among eligible independent sections or
  dependencies.
- [x] Verify that recursive macro placement remains intact; a global topological
  concatenation must not replace inline expansion.
- [x] Add fixtures where a dependency appears later in the Markdown than its use.

### 9. Add the optional `$[*]` root

- [x] Parse one root marker per selected language.
- [x] Emit only the root's reachable macro closure when it exists.
- [x] Warn and skip named blocks outside that closure.
- [x] Reject root extensions and multiple roots for one language.
- [x] Preserve rootless implicit-section behavior when no root is present.

### 10. Add single-use macros (`$[id]`)

- [x] Parse `$[id]` and its extension form `$[id]+`.
- [x] Keep references in the existing `@{id}` form.
- [x] Count references for each single-use macro, including references inside nested
  macros and extension pieces. `check` should validate the whole document; `emit`
  should validate its selected output closure before writing.
- [x] Make a second reference in the validated scope a hard error; report both source
  locations and never silently skip the later use.
- [x] Warn and skip an unreferenced single-use macro in rootless output.
- [x] Test first-use placement, nested use, duplicate use, cycles, and mixed roots.

### 11. Add extending macros

- [x] Parse `$name+` and `${name}+` as extension pieces; `+` is not part of the ID.
- [x] Require one matching base declaration and matching language/role.
- [x] Aggregate base and extension bodies in physical source order before resolving
  references.
- [x] Reject plain duplicate bases, missing bases, conflicting once/root roles, and
  root extensions.
- [x] Ensure references target the aggregated logical block, not individual pieces.

### 12. Improve diagnostics and warnings

- [x] Introduce stable diagnostic categories/codes for parse errors, graph errors,
  warnings, and CLI failures.
- [x] Include reference chains for missing IDs and cycles.
- [x] Make unused-block warnings deterministic and test their `stderr` output.
- [x] Add an opt-in strict-warning/deny-warning mode only after ordinary warning
  behavior is stable.
- [x] Retain source spans for future generated-line mapping, but do not block emission
  on traceback remapping.

### 13. Complete Markdown and language handling

- [x] Add parser fixtures for nested Markdown containers, varying fence lengths, CRLF,
  Unicode text, and info-string whitespace.
- [x] Confirm that the selected parser's block spans and code bodies match the behavior
  needed from GitHub-style Markdown.
- [x] Support the initial Python language aliases and reject unsupported emit languages
  clearly.
- [x] Test documents containing multiple languages; emit one selected language per
  invocation.

**Phase 2 exit condition:** the local syntax is documented by fixtures and the emitter
handles roots, recursive macros, single-use macros, extensions, ordering, warnings,
and mixed-language documents deterministically.

## Phase 3 — Python workflow and packaging

These tasks should remain small until the local emitter is proven.

### 14. Document the Python workflow

- [x] Add examples showing normal pytest functions, helper macros, roots, and extensions.
- [x] Document that GitHub/VS Code display source Markdown and do not expand `@{...}`.
- [x] Document the security boundary: emitting is not execution; piping to Python runs
  arbitrary generated code in the caller's environment.

### 15. Add an optional Python `run` convenience command

- [x] Wrap `emit` with an explicitly selected interpreter and working directory.
- [x] Forward process status and streams; add timeout/debug-file behavior only if needed.
- [x] Leave traceback-to-Markdown mapping as a later feature.

### 16. Build the pytest integration

- [x] Define opt-in `.md` collection patterns.
- [x] Generate one ordinary Python module per Markdown test file from its root or
  implicit output sections.
- [x] Preserve normal pytest discovery, fixtures, and module behavior.
- [x] Start with generated-file runtime locations; add Markdown mapping later.
- [x] Add PyO3 bindings only around the stable core API and package the thin Python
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

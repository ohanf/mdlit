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
- Historical ordering rule: do not start cross-file references or Rust/Cargo integration
  until the local Python `check`/`emit` loop is stable. The original local Python and
  pytest milestones are now complete; new work must update both `README.md` (current
  behavior) and `plan.md`/this file (future work) when contracts change.

## Current baseline

The original local resolver, Python CLI, `run` convenience command, PyO3 module, and
opt-in pytest integration through Phase 3 are implemented. `README.md` is authoritative
for that current interface, including explicit `--language` selection. `run` is a
legacy compatibility command slated for removal when the language-neutral output
contract lands. The inferred multi-language output, inline-TOML metadata, fallback
suffixes, diagnostic-span switch, and inspection artifacts in `plan.md` are planned
changes until their tasks are marked complete.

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
  mdlit check FILE
  mdlit emit FILE --language python
  mdlit emit FILE --language python | python
  ```

  Require `--language` initially, even though Python is the first backend.
- [x] Define expected exit status and `stderr` behavior for each invalid fixture.

**Done when:** a reviewer can understand the initial semantics from fixtures alone.

### 2. Bootstrap the Rust workspace

- [x] Create a Cargo workspace with `crates/mdlit-core` and `crates/mdlit-cli`.
- [x] Make `mdlit-core` a library and `mdlit-cli` the binary package exposing the `mdlit`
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

Implement the smallest useful front end in `mdlit-core` using pulldown-cmark's event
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

**Done when:** `mdlit check examples/basic.md` succeeds and every invalid fixture returns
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
  mdlit emit examples/basic.md --language python | python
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

### 15. (Historical) Add an optional Python `run` convenience command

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

## Phase 4 — Current-state documentation and next contract

This phase bridges the usable Python baseline to the next plan revision. Keep
`README.md` current-only, keep design decisions in `plan.md`, and mark each contract
change here only after tests and CLI behavior agree.

### 17. Make documentation ownership explicit

- [x] State in `README.md` that it documents the current checkout.
- [ ] Audit README examples against the shipped CLI and supported compact syntax.
- [ ] Keep future inferred-output, TOML-metadata, and inspection features out of the
  current-state guide until implemented.
- [ ] Add links from README to the relevant plan/tasks sections without duplicating the
  roadmap.

### 18. Remove the legacy `run` command

- [ ] Deprecate the current command and document `emit` plus an external pipe as the
  execution workflow.
- [ ] Remove `run` parsing, interpreter/cwd execution logic, tests, and user-facing
  help once inferred output is available.
- [ ] Keep execution in language-specific integrations or caller-controlled processes,
  not in the language-neutral core CLI.

### 19. Add extended inline-TOML metadata

- [ ] Add valid/invalid fixtures for required string `id`, `append`, `once`, and `sep`.
- [ ] Parse standard TOML string escapes and reject unknown fields, invalid types,
  malformed tables, empty IDs, invalid separators, and role conflicts.
- [ ] Preserve compact `$id`, `$[id]`, and `+` shorthand as equivalent simple forms.
- [ ] Apply each extension separator between aggregated pieces before reference
  expansion, with exact-output tests.

### 20. Infer output streams and destinations

- [ ] Remove `--language` from `check`/`emit`; infer languages from named/root blocks.
- [ ] Implement one-language stdout, optional `-o` basename, Markdown-stem defaults,
  and one suffixed file per language for multi-language documents.
- [ ] Make multiple languages without `-o` fail before stdout; stage multi-file writes
  to avoid partial results.
- [ ] Warn for unknown language backends/suffixes but still emit the stream using a safe
  suffix derived from its language tag; disambiguate collisions deterministically and
  test path safety.
- [ ] Implement and fixture the language-neutral aggregate root.

### 21. Make diagnostics configurable

- [ ] Render default clippy-like ASCII excerpts with primary and related spans.
- [ ] Add boolean `diagnostic_spans` configuration and CLI `--no-diagnostic-spans`; the
  concise mode must retain codes, messages, paths, line/column locations, and notes.
- [ ] Snapshot representative parse, graph, warning, output-planning, and CLI failures
  in both verbosity modes.

### 22. Add optional inspection artifacts

- [ ] Choose source-native visible-ID conventions or document the standard-GFM limit.
- [ ] Add opt-in index/TOC output listing IDs, languages, roles, locations, and source
  links without rewriting Markdown.
- [ ] Add opt-in Mermaid and DOT graph output with stable node IDs and reachability.

**Phase 4 exit condition:** the README describes only shipped behavior, while the
new metadata, inferred-output, diagnostics, and inspection contracts are fixture-backed
and reflected accurately in `plan.md`.

## Phase 5 — Future cross-file, backend, and project integration

Keep these tasks intentionally high-level. Split them after the inferred-output and
Python workflows expose real shared requirements.

### 23. Cross-file references

- [ ] Specify and fixture `#{file-name}@{foreign-id}`.
- [ ] Define relative-path resolution, quoting, path safety, language matching, cache
  scope, and cross-file cycle diagnostics.
- [ ] Extend the dependency graph across documents without changing local syntax.

### 24. Add backend consumers when justified

- [ ] Add another materialization or execution consumer only when a real workflow
  requires it; do not make a specific language backend a product prerequisite.
- [ ] Validate that consumer's native syntax/tooling without changing the core graph
  or reference model.
- [ ] Resolve consumer-specific source-location issues in the integration layer.

### 25. Native build-system integration

- [ ] Provide a native build-system adapter (for this repository, likely `build.rs` and
  `OUT_DIR`) that watches Markdown inputs.
- [ ] Generate consumer source without checked-in generated files.
- [ ] Add end-to-end build tests and rerun behavior before considering a project-specific
  subcommand.

### 26. Dogfood the native build path

- [ ] Move the Rust source for the PyO3 Python bindings into Markdown blocks as the
  first concrete consumer, if the native build path remains Cargo-based.
- [ ] Generate those bindings through the stable materializer and native build
  integration, while keeping core/bootstrap sources outside the generated path.
- [ ] Run package and pytest tests against the dogfooded bindings and retain useful
  Markdown source locations.

### 27. Hardening and release work

- [ ] Add performance measurements for large documents and deeply recursive graphs.
- [ ] Add fuzz/property tests for declaration and reference parsing where useful.
- [ ] Define compatibility policy for Markdown parser, Python, pytest, and Rust versions.
- [ ] Add generated-source debugging and, only when justified, source-map traceback
  translation.

## Definition of done for the current usable baseline

- [x] `check` validates a Markdown document without executing code.
- [x] `emit FILE --language python` produces a complete source file on `stdout`.
- [x] Recursive references, optional roots, single-use macros, and extensions have
  deterministic tested behavior.
- [x] Parse and graph failures identify Markdown locations.
- [x] GitHub/VS Code can display the original Markdown without preprocessing.
- [x] No generated documentation or implicit repository artifacts are required.

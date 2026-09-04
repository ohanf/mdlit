# MDLIT008: Language Mismatch [error]

## Rationale
Language-specific blocks can only reference other blocks belonging to the same language (or language-neutral blocks).
Cross-language references would inject foreign syntax into the emitted source file.

## Erroneous Markdown Example

```rust $rust_helper
pub fn helper() {}
```

```python $main
@{rust_helper}
```

## Remediation
Ensure referenced blocks share the same language as the referencing block.
To combine multiple languages, use a language-neutral root block (`$[*]`) or emit them separately with `-o`.

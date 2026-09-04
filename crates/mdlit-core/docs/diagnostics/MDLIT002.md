# MDLIT002: Malformed Macro Reference [error]

## Rationale
Macro references (`@{id}`) instruct mdlit to substitute the body of another named code block at that exact position and indentation.
References must be enclosed in braces and placed alone on their line (with optional indentation) so macro substitution remains unambiguous.

## Erroneous Markdown Example

```python $main
@{unclosed_reference
```

## Remediation
Ensure reference lines follow the form `@{id}` alone on the line, with matching closing brace `}` and a non-empty block identifier.

# MDLIT010: No Named Output Blocks [error]

## Rationale
The `mdlit emit` command produces source code from named blocks (`$id`) or root blocks (`$[*]`).
A document containing only prose and unlabelled or anonymous code fences has no emission target.

## Erroneous Markdown Example

```python
# Unnamed block without an $id or root $[*]
print("hello world")
```

## Remediation
Add a block identifier (`$name`) or root marker (`$[*]`) to the code block you wish to emit.

# MDLIT007: Missing Reference Target [error]

## Rationale
During macro expansion, mdlit resolves references (`@{id}`) against the set of defined blocks.
Referencing an identifier that has not been declared in the document or scope produces missing code.

## Erroneous Markdown Example

```python $main
@{does_not_exist}
```

## Remediation
Check the reference for typos, or declare the target block using `$id` in the document.

# MDLIT003: Duplicate Block ID [error]

## Rationale
Within a language, block identifiers act as unique addresses in the dependency graph.
Declaring multiple base blocks with the same ID creates ambiguity.
If multiple blocks should contribute to the same target, subsequent blocks must be marked as extensions using the `+` suffix or `append = true`.

## Erroneous Markdown Example

```python $same
one = 1
```

```python $same
two = 2
```

## Remediation
Rename one of the conflicting blocks to a distinct ID, or mark the subsequent block as an extension using `$id+` or `{ id = "...", append = true }`.

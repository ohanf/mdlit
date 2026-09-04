# MDLIT101: Unused or Unreachable Block [warning]

## Rationale
When an explicit root block (`$[*]`) is present, any named blocks not reachable through macro references from the root will not be emitted.
Similarly, an include-once block (`$[id]`) that is never referenced will not be included in the output.
mdlit warns about these unused blocks so you can remove dead code or fix missing references.

## Erroneous Markdown Example

```python $[unused]
unused_value = 1
```

```python $main
print("main without referencing unused")
```

## Remediation
Reference the block via `@{unused}`, or remove the unused block if it is no longer needed.

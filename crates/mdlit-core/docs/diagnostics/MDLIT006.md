# MDLIT006: Block Role Conflict [error]

## Rationale
A block is either a standard repeatable macro (`$id`) or an include-once macro (`$[id]`).
Extension blocks cannot alter the fundamental role established by the base declaration.

## Erroneous Markdown Example

```python $part
first = True
```

```python $[part]+
second = True
```

## Remediation
Ensure the base declaration and all of its extension blocks use the same role marker: use `$[id]` for include-once macros or `$id` for standard repeatable macros.

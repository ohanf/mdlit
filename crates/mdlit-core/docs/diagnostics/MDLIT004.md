# MDLIT004: Duplicate Root Declaration [error]

## Rationale
A root block (`$[*]`) designates the top-level entry point for emission.
Declaring multiple roots in the same language or neutral scope creates conflicting entry points, preventing mdlit from determining the primary emission sequence.

## Erroneous Markdown Example

```python $[*]
print(1)
```

```python $[*]
print(2)
```

## Remediation
Consolidate entry-point code into a single root block (`$[*]`), reference secondary blocks from the root via `@{block_id}`, or remove the root marker to emit independent sections.

# MDLIT009: Cyclical Reference [error]

## Rationale
Macro references cannot form a cycle (e.g. A references B, and B references A).
Recursive macro expansion would result in infinite recursion during code generation.

## Erroneous Markdown Example

```python $first
@{second}
```

```python $second
@{first}
```

## Remediation
Break the cycle by restructuring block relationships so the dependency graph is a directed acyclic graph (DAG), or factor shared logic into an independent third block.

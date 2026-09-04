# MDLIT011: Include-Once Macro Reused [error]

## Rationale
Include-once blocks (`$[id]`) are designed for non-idempotent fragments like imports or initializations.
Referencing them multiple times in an emitted output tree violates the guarantee that the block appears exactly once in the generated file.

## Erroneous Markdown Example

```python $[imports]
import math
```

```python $main
@{imports}
@{imports}
```

## Remediation
Remove duplicate references, move the reference to a common parent block, or change the declaration from include-once (`$[id]`) to a repeatable macro (`$id`).

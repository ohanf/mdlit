# lit

`lit` keeps Markdown as source for both documentation and executable code. Ordinary
Markdown clients render the original file; named fenced blocks are materialized only
when requested.

## Commands

```text
lit check examples/basic.md
lit emit examples/basic.md --language python | python
lit emit examples/basic.md --language python > generated.py
```

`stdout` contains generated source only. Parse and graph diagnostics, plus warnings,
go to `stderr`. Emission does not execute code or create files beside the Markdown
source. Piping generated output to Python runs it with the caller's existing
interpreter and environment. Use `--deny-warnings` on `check` or `emit` when warnings
must fail CI; denied warnings never produce generated stdout.

## Local syntax

The first info-string token is a language. A `$name` declaration makes a block
referenceable; `@{name}` on a complete line expands it at that location.

````markdown
```python $imports
from operator import add
```

```python $main
@{imports}
print(add(2, 3))
```
````

Without `$[*]`, ordinary named blocks that no named block references are implicit
output sections. A `$[*]` block is an explicit root and emits only its reachable
closure, warning about named blocks outside that closure. `$[name]` declares an
include-once block, and `$name+` / `${name}+` append source-order extension pieces to
a base declaration. `check` validates all named blocks and references; `emit` applies
include-once cardinality to its selected output closure.

Unnamed fenced blocks remain documentation/example code and are never emitted.

The initial CLI backend is Python. The core parser and resolver retain source spans
and support language-specific graphs so later backends can reuse the same API.

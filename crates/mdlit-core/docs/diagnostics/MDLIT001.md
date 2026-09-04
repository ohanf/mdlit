# MDLIT001: Malformed Code Block Declaration [error]

## Rationale
Code fence info-strings define block identity, roles, and configuration.
A block header may use compact syntax (`$id`, `$[id]`, `$[id]+`, `$[*]`) or inline TOML (`{ id = "..." }`).
Declarations that violate syntax rules, such as attempting to extend a root block (`$[*]+`), omitting a required block ID, or providing invalid TOML tables, cannot be resolved.

## Erroneous Markdown Example

```python $[*]+
print("root cannot be extended")
```

## Remediation
Ensure the block header uses valid compact shorthand (`$id`, `$[id]`, `$[id]+`, `$[*]`) or valid inline TOML (`{ id = "name" }`).
Root blocks (`$[*]`) define top-level entry points and cannot be declared as extensions (`+`).

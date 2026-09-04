# MDLIT005: Missing Extension Base [error]

## Rationale
An extension block (`$id+` or `append = true`) appends code to an existing base block.
If no base declaration (`$id`) appeared earlier in the document, there is no foundation to extend.

## Erroneous Markdown Example

```python $part+
value = 1
```

## Remediation
Declare the base block (`$part`) before declaring extension fragments (`$part+`), or remove the `+` / `append = true` marker if this block was intended to be the base declaration.

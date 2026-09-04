# MDLIT012: Multiple Language Outputs Inferred Without Output Path [error]

## Rationale
When emitting to standard output (stdout), mdlit requires the document to resolve to a single language stream.
When multiple languages are present, streaming to stdout would mix incompatible languages into one output stream.

## Erroneous Markdown Example

```python $py_main
print("hello from python")
```

```rust $rs_main
fn main() {
    println!("hello from rust");
}
```

## Remediation
Use the `-o` / `--output` option to write each language to its own file (e.g. `mdlit emit doc.md -o`).
Alternatively, define a language-neutral root block (`$[*]`) if streams should be intentionally combined.

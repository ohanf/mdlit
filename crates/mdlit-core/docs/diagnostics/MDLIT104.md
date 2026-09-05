# MDLIT104: Malformed YAML Frontmatter [warning]

## Rationale
mdlit documents can include optional YAML frontmatter delimited by `---` lines at the top of the file.
Configuration for mdlit belongs under the `mdlit` namespace key.
When the frontmatter contains invalid YAML syntax or invalid field types, mdlit emits a warning and continues processing code blocks.

## Erroneous Markdown Example

---
mdlit:
  output: [invalid, list, value]
---

```python $main
print("hello")
```

## Remediation
Check the syntax of the YAML frontmatter block at the top of the document.
Ensure that `mdlit` is a YAML mapping and that fields like `output` and `language` are strings.

# MDLIT102: Unrecognized Language Tag Fallback [warning]

## Rationale
mdlit is language-agnostic and supports code blocks in any programming language.
It recognizes standard language tags (e.g. `python`, `rust`, `c`, `javascript`, `typescript`) to determine canonical file extensions.
When an unrecognized language tag is used, mdlit emits a warning and falls back to using the tag itself as the file extension (`.{tag}`).

## Erroneous Markdown Example

```custom_dsl $main
entrypoint
```

## Remediation
Check the spelling of the language tag on your code block fence.
If using a custom or uncommon language, you can specify an explicit output filename with `-o output.ext`.

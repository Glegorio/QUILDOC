**English** · [Português](document-ir.pt-BR.md)

# Document IR Specification (`quildoc-ir`)

The **Document IR** is the format-independent semantic representation shared across OOXML parsers/writers, manipulation APIs, layout, and PDF emission.

## Design Principles

- Direct value ownership (`Vec`, structs, enums) — `Send + Sync` with no `Rc<RefCell<T>>` or `Arc<Mutex<T>>`.
- Separation of content (`Section` / `Block` / `Inline`), styling (`Stylesheet`, `ParagraphStyle`, `TextStyle`), and binary assets (`Resources` with `Arc<[u8]>`).
- Single internal layout unit: typographic point (`Pt`, where `1 pt = 1/72 inch`).

## Hierarchy

```text
Document
├── Metadata
├── Stylesheet
├── Resources
└── Sections: Vec<Section>
    ├── PageSetup (width, height, orientation, margins)
    ├── Header: Option<HeaderFooter>
    ├── Footer: Option<HeaderFooter>
    └── Blocks: Vec<Block>
        ├── Paragraph { style_id, style, inlines }
        │   └── Inline: TextRun | Link | Image | LineBreak
        ├── Table { style_id, style, column_widths, rows }
        │   └── TableRow { is_header, cells }
        │       └── TableCell { col_span, row_span, width, borders, blocks }
        ├── List { kind, style_id, items }
        ├── Image { resource_id, width, height, alt_text, alignment }
        └── PageBreak
```

## Style Resolution Precedence

`Stylesheet::resolve_paragraph_style` and `resolve_text_style` are pure and deterministic:
1. Library defaults (`ResolvedParagraphStyle::default()` / `ResolvedTextStyle::default()`).
2. Named style inheritance chain (`based_on`, root → leaf) with cycle detection (`CoreError::StyleInheritanceCycle`).
3. Block-level direct formatting (`ParagraphStyle`).
4. Inline direct formatting (`TextStyle`).

## Multi-Run Text Replacement (`Document::replace_text`)

- Traverses body paragraphs, table cells, list items, hyperlinks, headers, and footers.
- Matches across consecutive `TextRun`s so placeholders split by Word/LibreOffice (e.g. `["{{CLI", "ENT}}"]`) are replaced cleanly, inheriting the style of the first matched run.
- Empty `pattern` is a no-op returning `0`.

## Structural Validation (`Document::validate` / `validate_all`)

Verifies:
- Every `ResourceId` exists in `Document::resources`.
- Every `StyleId` exists in `Document::stylesheet` and has no inheritance cycles.
- `PageSetup` has positive finite dimensions and non-negative margins leaving positive printable area.
- All paragraph/text/border dimensions are finite (and positive/non-negative where required).
- All table cells have `col_span` and `row_span` in `1..=MAX_TABLE_SPAN` (`1_024`).

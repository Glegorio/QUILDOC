[English](document-ir.md) · **Português**

# Especificação do Document IR (`quildoc-ir`)

O **Document IR** é a representação intermediária semântica e independente de formato compartilhada entre parsers/writers OOXML, APIs de manipulação, motor de layout e backend PDF.

## Princípios

- Ownership direto por valor (`Vec`, structs e enums) — `Send + Sync`, sem `Rc<RefCell<T>>` ou `Arc<Mutex<T>>`.
- Separação entre conteúdo (`Section` / `Block` / `Inline`), aparência (`Stylesheet`, `ParagraphStyle`, `TextStyle`) e recursos binários (`Resources` com `Arc<[u8]>`).
- Unidade interna única de layout: ponto tipográfico (`Pt`, onde `1 pt = 1/72 polegada`).

## Hierarquia

```text
Document
├── Metadata
├── Stylesheet
├── Resources
└── Sections: Vec<Section>
    ├── PageSetup (largura, altura, orientação, margens)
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

## Precedência de Resolução de Estilos

`Stylesheet::resolve_paragraph_style` e `resolve_text_style` são puras e determinísticas:
1. Valores padrão da biblioteca (`ResolvedParagraphStyle::default()` / `ResolvedTextStyle::default()`).
2. Cadeia de herança de estilos nomeados (`based_on`, raiz → folha) com detecção de ciclos (`CoreError::StyleInheritanceCycle`).
3. Formatação direta do bloco (`ParagraphStyle`).
4. Formatação direta do elemento inline (`TextStyle`).

## Substituição Textual em Múltiplos Runs (`Document::replace_text`)

- Percorre corpo, células de tabela, itens de lista, hyperlinks, cabeçalhos e rodapés.
- Reconhece ocorrências distribuídas entre múltiplos `TextRun`s consecutivos (comum em DOCX), herdando o estilo do primeiro run da correspondência.
- Se `pattern` for vazio, retorna `0` sem alterar o documento.

## Validação Estrutural (`Document::validate` / `validate_all`)

Verifica:
- Todo `ResourceId` existe em `Document::resources`.
- Todo `StyleId` existe em `Document::stylesheet` e não forma ciclos de herança.
- `PageSetup` tem dimensões positivas finitas e margens não negativas deixando área imprimível positiva.
- Todas as medidas de parágrafo, texto e bordas são finitas (e positivas/não negativas conforme regra).
- Todas as células de tabela têm `col_span` e `row_span` em `1..=MAX_TABLE_SPAN` (`1_024`).

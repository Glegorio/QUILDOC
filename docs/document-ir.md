# Document IR — Especificação

O **Document IR** (`quildoc-ir`) é a representação intermediária semântica e independente de formato utilizada entre parsers (DOCX/XLSX), APIs de manipulação, motor de layout e backends de emissão (PDF).

## Princípios

- Ownership explícito por valor (`Vec`, structs e enums tipados).
- Sem `Rc<RefCell<T>>` ou `Arc<Mutex<T>>` na API pública.
- Separação entre conteúdo (`Section`/`Block`/`Inline`), aparência (`Stylesheet`, `ParagraphStyle`, `TextStyle`) e recursos binários (`Resources`).
- Unidade interna única de layout: ponto tipográfico (`Pt`, onde `1 pt = 1/72 polegada`).

## Hierarquia Conceitual

```text
Document
├── Metadata
├── Stylesheet
├── Resources
└── Sections: Vec<Section>
    ├── PageSetup (tamanho, orientação, margens)
    ├── Header: Option<HeaderFooter>
    ├── Footer: Option<HeaderFooter>
    └── Blocks: Vec<Block>
        ├── Paragraph { style_id, style, inlines }
        │   └── Inline: TextRun | Link | Image | LineBreak
        ├── Table { style_id, style, columns, rows }
        │   └── TableRow { is_header, cells }
        │       └── TableCell { col_span, row_span, width, style, blocks }
        ├── List { kind, style_id, items }
        ├── Image { resource_id, width, height, alt_text, alignment }
        └── PageBreak
```

## Precedência de Resolução de Estilos

A resolução de estilos efetivos (`ResolvedTextStyle` e `ResolvedParagraphStyle`) é determinística e não muta os estilos de origem:

1. Valores padrão da biblioteca (`Default` resolvido).
2. Cadeia de estilos nomeados herdados no `Stylesheet` (com detecção de ciclos).
3. Propriedades aplicadas diretamente ao bloco (`ParagraphStyle`).
4. Formatação direta do elemento inline (`TextStyle`).

Propriedades opcionais (`Option<T>`) diferenciam explicitamente "herdar" (`None`) de "valor explícito" (`Some(v)`).

## Substituição Textual (`replace_text`)

A operação `Document::replace_text(pattern, replacement)`:
- Percorre parágrafos no corpo, em células de tabela, em itens de lista e em cabeçalhos/rodapés.
- Trata texto distribuído entre múltiplos `TextRun` consecutivos (comportamento comum em arquivos DOCX onde placeholders como `{{CLIENTE}}` são fragmentados pelo editor).
- Quando um match cruza múltiplos `TextRun`, o texto substituído herda o estilo do primeiro `TextRun` envolvido no match, preservando os prefixos/sufixos restantes de cada run afetado.
- Se `pattern` for vazio, a operação não realiza alterações e retorna `0`.

## Invariantes e Validação Estrutural (`Document::validate`)

A validação estrutural verifica:
- Referências de `ResourceId` em imagens (de bloco e inline) existem em `Document::resources`.
- Referências de `StyleId` em blocos, runs e herança `based_on` existem no `Stylesheet` e não formam ciclos de herança.
- Configurações de página (`PageSetup`) possuem dimensões positivas e margens válidas (soma de margens menor que a largura/altura da página).
- Células de tabela possuem `col_span >= 1` e `row_span >= 1`, e as linhas não possuem inconsistências estruturais graves (ex.: mesclagens sobrepostas ou largura negativa).

## Processo de Evolução

Qualquer alteração estrutural na IR que afete compatibilidade ou múltiplos crates deve ser documentada em um ADR em `docs/decisions/`.

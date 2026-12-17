# Arquitetura do `quildoc`

## Visão Geral

O `quildoc` é organizado como um Cargo Workspace modular centrado em um modelo semântico independente de formato denominado **Document IR**, implementado em `quildoc-ir`.

```text
                 ┌─────────────────┐
                 │    quildoc-ir   │
                 └────────┬────────┘
                          │
          ┌───────────────┼────────────────┐
          │               │                │
          ▼               ▼                ▼
   ┌────────────┐  ┌─────────────┐  ┌────────────┐
   │ quildoc-ooxml│  │ quildoc-layout│  │  Extensões │
   └────────────┘  └──────┬──────┘  └────────────┘
                          │
                          ▼
                    ┌───────────┐
                    │ quildoc-pdf │
                    └───────────┘

                    ┌───────────┐
                    │   quildoc   │
                    │  Facade   │
                    └───────────┘
```

## Responsabilidades dos Crates

| Crate | Responsabilidade | Estado Atual |
|---|---|---|
| `quildoc-ir` | Document IR, unidades tipográficas, estilos e herança, recursos, diagnósticos, erros, manipulação e contratos de I/O | Implementado (v0.1 — Fase 1 concluída) |
| `quildoc-ooxml` | Leitura/escrita DOCX e leitura (incluindo incremental) XLSX sobre pacotes ZIP/XML | Implementado (Fases 2–3 concluídas) |
| `quildoc-layout` | Registro de fontes, shaping, quebra de linha, posicionamento e paginação independente de PDF | Implementado (Fase 4 concluída) |
| `quildoc-pdf` | Emissão de documentos PDF a partir da árvore de layout | Implementado (Fase 5 concluída) |
| `quildoc` | Fachada pública com reexports, feature flags e `prelude` opcional | Implementado (v0.1 — Fase 1 concluída) |

## Regras de Dependência

1. `quildoc-ir` não depende de nenhum outro crate do workspace nem de bibliotecas nativas.
2. Crates internos não dependem da fachada `quildoc`.
3. `quildoc-ooxml` depende apenas de `quildoc-ir` (e de suas dependências puramente Rust de ZIP/XML quando habilitadas na Fase 2).
4. `quildoc-layout` depende de `quildoc-ir` e não emite PDF.
5. `quildoc-pdf` depende de `quildoc-ir` e `quildoc-layout`.

## Decisões Arquiteturais (ADRs)

- [ADR-0001: Organização do Cargo Workspace e MSRV](decisions/0001-cargo-workspace.md)
- [ADR-0002: Ownership e Armazenamento de Recursos no Document IR](decisions/0002-document-ir-ownership.md)
- [ADR-0003: Estratégia de Parsing OOXML (`zip` e `quick-xml`)](decisions/0003-ooxml-parser-strategy.md)
- [ADR-0004: Dialeto Ergonômico da API Pública (`quildoc`)](decisions/0004-ergonomic-api-dialect.md)
- [ADR-0005: Motor de Layout e Tipografia (`quildoc-layout` com `ttf-parser`)](decisions/0005-layout-and-typography.md)
- [ADR-0006: Backend de Emissão PDF (`quildoc-pdf` com `pdf-writer` e `png`)](decisions/0006-pdf-backend.md)

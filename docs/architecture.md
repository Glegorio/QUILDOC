# Arquitetura do `oxdoc`

## Visão Geral

O `oxdoc` é organizado como um Cargo Workspace modular centrado em um modelo semântico independente de formato denominado **Document IR**, implementado em `oxdoc-core`.

```text
                 ┌─────────────────┐
                 │    oxdoc-core   │
                 └────────┬────────┘
                          │
          ┌───────────────┼────────────────┐
          │               │                │
          ▼               ▼                ▼
   ┌────────────┐  ┌─────────────┐  ┌────────────┐
   │ oxdoc-ooxml│  │ oxdoc-layout│  │  Extensões │
   └────────────┘  └──────┬──────┘  └────────────┘
                          │
                          ▼
                    ┌───────────┐
                    │ oxdoc-pdf │
                    └───────────┘

                    ┌───────────┐
                    │   oxdoc   │
                    │  Facade   │
                    └───────────┘
```

## Responsabilidades dos Crates

| Crate | Responsabilidade | Estado Atual |
|---|---|---|
| `oxdoc-core` | Document IR, unidades tipográficas, estilos e herança, recursos, diagnósticos, erros, manipulação e contratos de I/O | Implementado (v0.1 — Fase 1 concluída) |
| `oxdoc-ooxml` | Leitura/escrita DOCX e leitura (incluindo incremental) XLSX sobre pacotes ZIP/XML | Implementado (Fases 2–3 concluídas) |
| `oxdoc-layout` | Registro de fontes, shaping, quebra de linha, posicionamento e paginação independente de PDF | Implementado (Fase 4 concluída) |
| `oxdoc-pdf` | Emissão de documentos PDF a partir da árvore de layout | Implementado (Fase 5 concluída) |
| `oxdoc` | Fachada pública com reexports, feature flags e `prelude` opcional | Implementado (v0.1 — Fase 1 concluída) |

## Regras de Dependência

1. `oxdoc-core` não depende de nenhum outro crate do workspace nem de bibliotecas nativas.
2. Crates internos não dependem da fachada `oxdoc`.
3. `oxdoc-ooxml` depende apenas de `oxdoc-core` (e de suas dependências puramente Rust de ZIP/XML quando habilitadas na Fase 2).
4. `oxdoc-layout` depende de `oxdoc-core` e não emite PDF.
5. `oxdoc-pdf` depende de `oxdoc-core` e `oxdoc-layout`.

## Decisões Arquiteturais (ADRs)

- [ADR-0001: Organização do Cargo Workspace e MSRV](decisions/0001-cargo-workspace.md)
- [ADR-0002: Ownership e Armazenamento de Recursos no Document IR](decisions/0002-document-ir-ownership.md)
- [ADR-0003: Estratégia de Parsing OOXML (`zip` e `quick-xml`)](decisions/0003-ooxml-parser-strategy.md)
- [ADR-0004: Dialeto Ergonômico da API Pública (`oxdoc`)](decisions/0004-ergonomic-api-dialect.md)
- [ADR-0005: Motor de Layout e Tipografia (`oxdoc-layout` com `ttf-parser`)](decisions/0005-layout-and-typography.md)
- [ADR-0006: Backend de Emissão PDF (`oxdoc-pdf` com `pdf-writer` e `png`)](decisions/0006-pdf-backend.md)

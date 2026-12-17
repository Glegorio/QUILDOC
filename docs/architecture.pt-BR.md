[English](architecture.md) · **Português**

# Arquitetura do Workspace (`quildoc`)

## Visão Geral

O `quildoc` é organizado como um Cargo Workspace modular centrado em um modelo semântico independente de formato (**Document IR**), implementado em `quildoc-ir`.

```text
                 ┌─────────────────┐
                 │    quildoc-ir   │  Document IR, estilos, unidades (Pt), validação
                 └────────┬────────┘
                          │
          ┌───────────────┼────────────────┐
          ▼               ▼                ▼
   ┌────────────┐  ┌─────────────┐  ┌────────────┐
   │quildoc-ooxml│  │quildoc-layout│  │ Extensões  │
   └────────────┘  └──────┬──────┘  └────────────┘
                          ▼
                    ┌───────────┐
                    │quildoc-pdf│
                    └───────────┘

                    ┌───────────┐
                    │  quildoc  │  Fachada, CLI, prelude, feature flags
                    └───────────┘
```

## Responsabilidades dos Crates

| Crate | Responsabilidade | Deps Externas Diretas |
|---|---|---|
| `quildoc-ir` | Document IR, builders fluentes, unidades tipográficas (`Pt`), herança de estilos em 4 níveis, recursos `Arc<[u8]>`, diagnósticos, `replace_text`, `validate`, contratos de I/O | **0** (apenas `std`) |
| `quildoc-ooxml` | Camada OPC/ZIP segura (`SecurityLimits`), leitura/escrita DOCX (múltiplas seções), leitura e streaming incremental XLSX (`XlsxStreamReader`) | `zip`, `quick-xml` |
| `quildoc-layout` | `FontRegistry` (`ttf-parser` + fallback Standard 14), quebra de linha, paginação, tabelas multipágina com repetição de cabeçalho, `LayoutTree` independente de PDF | `ttf-parser` |
| `quildoc-pdf` | Emissão PDF 1.7, fontes Standard 14 e TrueType Unicode (`CIDFontType2` + `ToUnicode`), PNG com alpha `/SMask`, JPEG (`DeviceGray`/`DeviceRGB`/`DeviceCMYK`), links URI seguros | `pdf-writer`, `png`, `flate2`, `ttf-parser` |
| `quildoc` | Fachada pública, funções de topo, `prelude`, feature flags (`docx`, `xlsx`, `pdf`) e binário CLI | Apenas crates do workspace |

## Regras de Dependência

1. `quildoc-ir` possui zero dependências externas e nunca depende de crates de formato.
2. Crates internos nunca dependem da fachada `quildoc`.
3. `quildoc-layout` nunca depende de `quildoc-pdf`.

## Registros de Decisão Arquitetural (ADRs)

- [ADR-0001: Organização do Cargo Workspace e MSRV](decisions/0001-cargo-workspace.md)
- [ADR-0002: Ownership e Armazenamento de Recursos no Document IR](decisions/0002-document-ir-ownership.md)
- [ADR-0003: Estratégia de Parsing OOXML (`zip` e `quick-xml`)](decisions/0003-ooxml-parser-strategy.md)
- [ADR-0004: Dialeto Ergonômico da API Pública](decisions/0004-ergonomic-api-dialect.md)
- [ADR-0005: Motor de Layout e Tipografia (`ttf-parser`)](decisions/0005-layout-and-typography.md)
- [ADR-0006: Backend de Emissão PDF (`pdf-writer` e `png`)](decisions/0006-pdf-backend.md)

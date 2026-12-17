# ADR-0006: Backend de Emissão PDF (`quildoc-pdf` com `pdf-writer` e `png`)

- **Estado:** Aprovada
- **Data:** 2026-12-17

## Contexto

A Fase 5 (`quildoc-pdf`) precisa converter `LayoutTree` + `Document` em documentos PDF válidos (PDF 1.7), incorporando fontes, imagens PNG/JPEG, primitivas vetoriais, links clicáveis e metadados, sem ferramentas externas.

## Problema

Selecionar bibliotecas Rust puras e seguras para emissão de objetos PDF e decodificação segura de imagens PNG (incluindo canal alpha).

## Decisão

Adotar no `quildoc-pdf`:
1. **`pdf-writer` (`0.12.x`, licença `MIT OR Apache-2.0`):** geração de PDF 1.7 fortemente tipada e de baixo nível, sem dependências nativas, usada em produção pelo Typst.
2. **`png` (`0.17.x`, licença `MIT OR Apache-2.0`):** decodificação puramente Rust de imagens PNG (RGB/RGBA/Grayscale/Palette), separando canal alpha em `/SMask` quando presente e validando dimensões máximas (`16_384 × 16_384` px) contra alocação abusiva.
3. **`flate2` (`1.x`, já presente no workspace via `zip`, backend puramente Rust `miniz_oxide`):** compressão `FlateDecode` para streams de conteúdo, fontes incorporadas e pixels PNG.
4. **JPEG:** passthrough direto (`DCTDecode`) após leitura segura dos marcadores SOF0/SOF2 para dimensões e espaço de cor (`DeviceRGB` / `DeviceGray`).

## Alternativas Consideradas

- **`printpdf`:** abstração mais opinativa e menos flexível para incorporar fontes TrueType CIDFontType2 e primitivas direto da nossa `LayoutTree`.

## Consequências

- **Positivas:** controle total sobre PDF gerado, zero dependências C, suporte real a PNG com transparência, JPEG sem recompressão, links URI clicáveis e incorporação de fontes TrueType Unicode.
- **Negativas:** maior responsabilidade na montagem de objetos PDF (mitigada por testes de estrutura e validação de PDFs gerados).

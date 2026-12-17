# Segurança — Modelo de Ameaças e Práticas

## Princípio Fundamental

Todo arquivo recebido externamente (DOCX, XLSX, ZIP, XML, imagens PNG/JPEG e fontes TrueType/OpenType) é tratado como **entrada não confiável**.

## Medidas Obrigatórias (RNF-003)

### Implementadas na Fase 1 (`quildoc-ir`)
- Ausência de código `unsafe` (`#![forbid(unsafe_code)]` em todos os crates do workspace na fase inicial).
- Ausência de `unwrap()`, `expect()` ou `panic!()` em caminhos públicos de validação e manipulação.
- Erros estruturados (`CoreError`) separados de avisos não fatais (`Diagnostics`).
- Detecção de ciclos em herança de estilos (`Stylesheet`) para evitar recursão infinita ou loops ilimitados.
- Validação de dimensões numéricas finitas e positivas em `PageSetup`, imagens e tabelas.

### Implementadas na Fase 2 (`quildoc-ooxml`)
- `SecurityLimits` configurável para: tamanho máximo do arquivo comprimido (`max_archive_bytes`), quantidade máxima de entradas ZIP (`max_entries`), tamanho máximo descompactado por parte (`max_part_bytes`), total acumulado descompactado (`max_total_uncompressed_bytes`), razão máxima de compressão para proteção contra *ZIP bombs* (`max_compression_ratio`) e profundidade máxima de XML (`max_xml_depth`).
- Leitura limitada por fluxo (`Read::take`), sem confiar exclusivamente nos tamanhos declarados nos cabeçalhos ZIP.
- Validação e normalização estrita de caminhos ZIP e alvos de relacionamento (rejeição de `..`, caminhos absolutos, `\` e bytes NUL).
- Parsing XML orientado a eventos via `quick-xml` sem resolução de entidades externas (proteção contra XXE).

### Planejadas para Fases 3–5 (`quildoc-ooxml`, `quildoc-layout`, `quildoc-pdf`)
- Validação de dimensões máximas de imagens antes de decodificação/alocação de buffers.
- Fuzz testing (`cargo-fuzz`) dos parsers ZIP/XML e decodificação de imagens.

## Política de Dependências

Novas dependências exigem registro prévio de nome, versão, licença (compatível com `MIT OR Apache-2.0`), MSRV, suporte aos targets e justificativa técnica. Na Fase 1, `quildoc-ir` possui zero dependências obrigatórias.

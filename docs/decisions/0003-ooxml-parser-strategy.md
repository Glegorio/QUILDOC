# ADR-0003: Estratégia de Parsing OOXML (`zip` e `quick-xml`)

- **Estado:** Aprovada
- **Data:** 2026-12-17

## Contexto

Na camada `quildoc-ooxml`, precisamos abrir pacotes OOXML (arquivos ZIP contendo XMLs de conteúdo, relacionamentos, estilos, numeração e mídia), validar limites de segurança e fazer parsing XML orientado a eventos sem dependências nativas C/C++, mantendo compatibilidade com `wasm32-unknown-unknown`.

## Problema

Selecionar crates Rust estáveis, mantidas, com licenças compatíveis com `MIT OR Apache-2.0` e que permitam leitura segura de ZIP e XML orientada a eventos.

## Decisão

Adotar duas dependências puramente Rust no `quildoc-ooxml`:

1. **`zip` (`2.x`, `default-features = false, features = ["deflate-flate2"]` ou `["deflate"]` com backend puramente Rust):**
   - **Responsabilidade:** leitura e escrita de arquivos ZIP/OPC.
   - **Licença:** MIT.
   - **Justificativa:** padrão consolidado no ecossistema Rust, suporta acesso aleatório (`Read + Seek`) e compilação sem dependências C quando configurado sem `bzip2`/`zstd`/`aes-crypto`.
   - **Segurança:** o `quildoc-ooxml` não confia nos tamanhos declarados no cabeçalho ZIP; todas as leituras passam por `std::io::Read::take(limit)` com controle explícito de total descompactado, quantidade de entradas, razão de compressão e normalização de caminhos.
2. **`quick-xml` (`0.37.x`):**
   - **Responsabilidade:** parsing e serialização XML orientada a eventos (`Reader::read_event_into`).
   - **Licença:** MIT.
   - **Justificativa:** alto desempenho, zero resolução de entidades externas (proteção nativa contra XXE), suporte a namespaces e controle explícito de profundidade de aninhamento.

## Alternativas Consideradas

- **`roxmltree`:** exige carregar toda a árvore DOM em memória; inadequado para leitura incremental de grandes planilhas XLSX na Fase 3.
- **`xml-rs`:** menor desempenho e menos ergonômico para escrita OOXML na Fase 3.

## Consequências

- **Positivas:** zero dependências C/nativas obrigatórias; baixo uso de memória no parsing XML; proteção nativa contra XXE; compatível com Linux, Windows, macOS e WASM.
- **Negativas:** parsing orientado a eventos exige máquinas de estado explícitas para elementos aninhados (tabelas, listas, runs), mitigado por decomposição modular em `quildoc-ooxml/src/docx/`.

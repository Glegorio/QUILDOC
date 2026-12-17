# ADR-0005: Motor de Layout e Tipografia (`quildoc-layout` com `ttf-parser`)

- **Estado:** Aprovada
- **Data:** 2026-12-17

## Contexto

A Fase 4 (`quildoc-layout`) precisa resolver estilos efetivos, carregar fontes TrueType/OpenType a partir de bytes, medir texto, realizar quebra de linha e paginar blocos, listas e tabelas em uma estrutura posicionada (`LayoutTree`) completamente independente do backend PDF.

## Problema

Selecionar uma biblioteca Rust pura, segura, sem dependências nativas C/C++ e compatível com `wasm32-unknown-unknown` para leitura de tabelas e métricas de fontes TrueType/OpenType.

## Decisão

1. Adotar **`ttf-parser` (`0.25.x`, licença `MIT OR Apache-2.0`)** no `quildoc-layout` para parsing seguro e zero-copy de fontes TrueType/OpenType (`units_per_em`, `ascender`, `descender`, `line_gap`, `glyph_index`, `glyph_hor_advance`).
2. Implementar `FontRegistry` permitindo:
   - Carregar fontes TTF/OTF via bytes (`load_bytes`) ou arquivo (`load_file`) armazenando `Arc<[u8]>`.
   - Definir fonte padrão (`set_default`).
   - Resolver família + estilo (`bold`, `italic`) com fallback determinístico para métricas padrão (Helvetica Standard 14) quando nenhuma fonte TTF for fornecida, registrando `DiagnosticCode::MissingFont` / `FontSubstituted` quando uma família customizada não for encontrada.
3. Produzir `LayoutTree` independente de PDF, com coordenadas top-down em pontos tipográficos (`Pt`), páginas, linhas de texto posicionadas, retângulos, linhas, imagens e áreas de hyperlink.

## Alternativas Consideradas

- **Chamar fontes do sistema via FreeType/Fontconfig:** rejeitado por violar a portabilidade, introduzir dependências C nativas e quebrar determinismo entre SOs e WASM.

## Consequências

- **Positivas:** determinismo total entre Linux/Windows/macOS/WASM; zero dependências C; permite testar layout sem emitir PDF; uso imediato zero-config com métricas padrão ou fontes TTF customizadas.
- **Negativas:** scripts complexos (árabe/indic com ligaturas avançadas) ficam limitados na v0.4 até eventual integração futura com `rustybuzz` (documentado em `docs/compatibility.md`).

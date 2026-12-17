# ADR-0001: Organização do Cargo Workspace, MSRV e Feature Flags

- **Estado:** Aprovada
- **Data:** 2026-12-17

## Contexto

O `quildoc` precisa suportar múltiplos formatos (DOCX, XLSX, PDF) de forma modular, permitindo que usuários habilitem apenas os recursos necessários e evitando acoplamento entre parsers, motor de layout e backends de emissão.

## Problema

Definir a estrutura do Cargo Workspace, a edição Rust, a MSRV inicial e o esquema de dependências e feature flags antes de implementar qualquer código.

## Decisão

1. Organizar o projeto como um Cargo Workspace com 5 crates em `crates/`:
   - `quildoc-ir`: núcleo semântico (Document IR, estilos, unidades, diagnósticos, erros, contratos de I/O). Zero dependências obrigatórias.
   - `quildoc-ooxml`: leitura/escrita OOXML (DOCX e XLSX). Depende apenas de `quildoc-ir`.
   - `quildoc-layout`: motor de layout e paginação. Depende apenas de `quildoc-ir`.
   - `quildoc-pdf`: backend PDF. Depende de `quildoc-ir` e `quildoc-layout`.
   - `quildoc`: fachada pública com feature flags (`docx`, `xlsx`, `pdf`) e `prelude` opcional.
2. Adotar `edition = "2024"` e fixar a MSRV inicial em `rust-version = "1.85"` (primeira release estável com suporte à Edition 2024), centralizados via `[workspace.package]`.
3. Habilitar `#![forbid(unsafe_code)]` em todos os crates do workspace nesta fase.
4. Configurar `default = ["docx", "xlsx", "pdf"]` na fachada `quildoc`, garantindo que `--no-default-features` e cada feature isolada compilem de forma independente.

## Alternativas Consideradas

- **Crate monolítico único:** rejeitado por violar a separação de responsabilidades, dificultar reuso parcial e inflar dependências transitivas.
- **Edition 2021 com MSRV mais antiga:** rejeitada porque o projeto é novo (2026) e `edition = "2024"` traz melhorias de ergonomia e segurança sem restringir ambientes modernos.

## Consequências

- **Positivas:** fronteiras arquiteturais garantidas pelo compilador; build incremental rápido; fácil validação de features isoladas e compatibilidade futura com WASM.
- **Negativas:** maior número de manifests `Cargo.toml` para manter sincronizados (mitigado por `[workspace.package]` e `[workspace.dependencies]`).

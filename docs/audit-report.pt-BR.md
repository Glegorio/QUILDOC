[English](audit-report.md) · **Português**

# Relatório de Auditoria Funcional e de Segurança — `quildoc` v0.1

Data: `2026-12-17`
Suíte de testes: **46 testes aprovados** (`44` de integração/segurança/regressão + `2` doc-tests), incluindo `17` testes adversariais em `crates/quildoc/tests/audit_tests.rs`.

## Achados e Estado de Resolução

Todos os 8 achados descobertos na auditoria adversarial foram **corrigidos e verificados** por testes de regressão automatizados:

| ID | Severidade | Problema | Correção Aplicada e Verificação |
|---|---|---|---|
| **SEC-001** | Alta | DoS / OOM via `<w:gridSpan>` gigante em tabelas DOCX | Adicionado `SecurityLimits::max_table_span` (`1.024`), `MAX_TABLE_SPAN` em `quildoc-ir` e teto de colunas em `quildoc-layout`. Verificado por `reg_sec_001_rejects_giant_grid_span_in_docx_table`. |
| **SEC-002** | Alta | Possível OOM em PNG `16.384 × 16.384` RGBA (1 GiB) e URIs inseguras no PDF | Adicionados `MAX_IMAGE_PIXELS = 25.000.000` e `MAX_DECODED_IMAGE_BYTES = 64 MiB` antes da alocação PNG; adicionado `is_safe_pdf_uri` bloqueando `javascript:`, `data:`, `vbscript:` e caracteres de controle. Verificado por `reg_sec_002_blocks_unsafe_javascript_pdf_uri`. |
| **SEC-003** | Média | `XlsxStreamReader` não checava `max_part_bytes` dentro de uma única `<row>` gigante | Checagem `buffer_position() > max_part_bytes` adicionada dentro de `parse_row`, retornando `OoxmlError::SecurityLimitExceeded`. |
| **BUG-001** | Média | Panic por integer overflow em `XlsxDateTime::from_excel_serial` com floats extremos (`1e20`) | Intervalo limitado a `0.0..2_958_466.0` (até o ano 9999). Verificado por `reg_bug_001_xlsx_extreme_serial_returns_none_without_panic`. |
| **BUG-002** | Média | `Document::validate()` não rejeitava `NaN`/`Infinity` em `ParagraphStyle` e `Border` | Validação adicionada para espaçamentos, recuos, `line_height`, `letter_spacing`, `cell_padding` e bordas. Verificado por `reg_bug_002_validate_rejects_nan_and_infinity_in_paragraph_style`. |
| **BUG-003** | Média | `PageSetup` de múltiplas seções (Retrato → Paisagem) perdido no round-trip DOCX | Emissão de `<w:pPr><w:sectPr>` em seções intermediárias no `DocxWriter` e divisão de seções no `DocxReader`. Verificado por `reg_bug_003_docx_round_trips_multi_section_portrait_and_landscape`. |
| **BUG-004** | Baixa | Palavra única gigante (ex.: URL longa) transbordava margem no `LayoutEngine` | Adicionada quebra por caractere (`split_oversized_token`). Verificado por `reg_bug_004_layout_breaks_oversized_single_word_within_page_width`. |
| **BUG-005** | Baixa | JPEG CMYK (`components == 4`) emitido como `DeviceRGB` no PDF | Adicionado `JpegColorSpace::Cmyk` emitindo `/DeviceCMYK` e rejeição de contagens inválidas. Verificado por `reg_bug_005_cmyk_jpeg_emits_device_cmyk_in_pdf`. |

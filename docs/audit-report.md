**English** · [Português](audit-report.pt-BR.md)

# Functional & Security Audit Report — `quildoc` v0.1

Date: `2026-12-17`
Test suite: **46 tests passing** (`44` integration/security/regression tests + `2` doc-tests), including `17` adversarial tests in `crates/quildoc/tests/audit_tests.rs`.

## Findings & Resolution Status

All 8 findings discovered during the adversarial audit have been **fixed and verified** with automated regression tests:

| ID | Severity | Issue | Fix Applied & Verification |
|---|---|---|---|
| **SEC-001** | High | DoS / OOM via huge `<w:gridSpan>` in DOCX tables | Added `SecurityLimits::max_table_span` (`1,024`), `MAX_TABLE_SPAN` in `quildoc-ir`, and column cap in `quildoc-layout`. Verified by `reg_sec_001_rejects_giant_grid_span_in_docx_table`. |
| **SEC-002** | High | PNG pixel buffer OOM (`16,384 × 16,384` RGBA = 1 GiB) & unsafe PDF URIs | Added `MAX_IMAGE_PIXELS = 25,000,000` and `MAX_DECODED_IMAGE_BYTES = 64 MiB` before PNG buffer allocation; added `is_safe_pdf_uri` blocking `javascript:`, `data:`, `vbscript:`, and control chars. Verified by `reg_sec_002_blocks_unsafe_javascript_pdf_uri`. |
| **SEC-003** | Medium | `XlsxStreamReader` did not enforce `max_part_bytes` inside a single huge `<row>` | Enforced `buffer_position() > max_part_bytes` inside `parse_row` so oversized rows return `OoxmlError::SecurityLimitExceeded`. |
| **BUG-001** | Medium | Integer overflow panic in `XlsxDateTime::from_excel_serial` for huge floats (`1e20`) | Bounded accepted serials to `0.0..2_958_466.0` (up to year 9999). Verified by `reg_bug_001_xlsx_extreme_serial_returns_none_without_panic`. |
| **BUG-002** | Medium | `Document::validate()` missed `NaN`/`Infinity` in `ParagraphStyle` and `Border` | Added finite/non-negative/positive validation across paragraph spacing, indents, `line_height`, `letter_spacing`, `cell_padding`, and borders. Verified by `reg_bug_002_validate_rejects_nan_and_infinity_in_paragraph_style`. |
| **BUG-003** | Medium | Multi-section `PageSetup` (Portrait → Landscape) lost during DOCX round-trip | Emitted intermediate `<w:pPr><w:sectPr>` in `DocxWriter` and split sections in `DocxReader`. Verified by `reg_bug_003_docx_round_trips_multi_section_portrait_and_landscape`. |
| **BUG-004** | Low | Single oversized word (e.g. long URL) overflowed page margin in `LayoutEngine` | Added `split_oversized_token` character-boundary wrapping. Verified by `reg_bug_004_layout_breaks_oversized_single_word_within_page_width`. |
| **BUG-005** | Low | CMYK JPEG (`components == 4`) emitted as `DeviceRGB` in PDF | Added `JpegColorSpace::Cmyk` emitting `/DeviceCMYK` and rejected invalid component counts. Verified by `reg_bug_005_cmyk_jpeg_emits_device_cmyk_in_pdf`. |

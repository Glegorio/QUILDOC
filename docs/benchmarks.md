**English** · [Português](benchmarks.pt-BR.md)

# Reproducible Benchmarks (`quildoc`)

Run the benchmark executable included in the workspace in release mode:

```bash
cargo run --release -p quildoc --example benchmark
```

## Test Environment

- **OS / Arch:** Windows `x86_64`
- **Toolchain:** `rustc 1.100.1` (`cargo 1.100.1`)
- **Profile:** `--release`
- **Features:** default (`docx`, `xlsx`, `pdf`)

## Measured Results

### 1. 10-Page End-to-End Pipeline (text, lists, tables, headers & footers)

| Stage | Measured Time | Output |
|---|---|---|
| `DocxWriter` (`to_docx_bytes`) | `2.63 ms` | `3,611 bytes` (`.docx`) |
| `DocxReader` (`read_docx_bytes`) | `1.40 ms` | `Document` IR |
| `Document::replace_text` | `0.18 ms` | In-memory replacement |
| `LayoutEngine::layout` | `0.73 ms` | `10` paginated pages |
| `PdfRenderer::render_layout` | `3.00 ms` | `11,432 bytes` (`.pdf`) |
| **Total end-to-end** | **~7.94 ms** | — |

### 2. XLSX Incremental Streaming (`100,000 rows × 5 columns` = `500,000 cells`)

| Metric | Result |
|---|---|
| Compressed `.xlsx` size | `2,567,647 bytes` (~2.45 MiB) |
| Streamed rows (`XlsxStreamReader`) | `100,000` rows (`500,000` cells) |
| Elapsed time | `478.12 ms` |
| Throughput | **~209,153 rows/s** |

> **Methodology note:** Numbers reflect in-memory synthetic fixtures built by `benchmark.rs` without disk I/O and using Standard 14 PDF fonts. Real-world latency varies with storage speed, high-resolution raster images, large TrueType fonts, and `sharedStrings.xml` size.

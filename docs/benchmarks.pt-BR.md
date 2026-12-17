[English](benchmarks.md) · **Português**

# Benchmarks Reproduzíveis (`quildoc`)

Execute o executável de benchmark incluído no workspace em modo release:

```bash
cargo run --release -p quildoc --example benchmark
```

## Ambiente de Execução

- **Sistema Operacional:** Windows (`x86_64`)
- **Compilador:** `rustc 1.100.1` (`cargo 1.100.1`)
- **Perfil:** `--release` (otimizado)
- **Features habilitadas:** padrão (`docx`, `xlsx`, `pdf`)

## Resultados Medidos

### 1. Pipeline completo de 10 páginas (texto, listas, tabelas, cabeçalho e rodapé)

| Etapa | Tempo Medido | Tamanho / Saída |
|---|---|---|
| `DocxWriter` (`to_docx_bytes`) | `2.63 ms` | `3.611 bytes` (`.docx`) |
| `DocxReader` (`read_docx_bytes`) | `1.40 ms` | `Document` IR |
| `Document::replace_text` | `0.18 ms` | Substituição em memória |
| `LayoutEngine::layout` | `0.73 ms` | `10` páginas posicionadas |
| `PdfRenderer::render_layout` | `3.00 ms` | `11.432 bytes` (`.pdf`) |
| **Total ponta a ponta** | **~7.94 ms** | — |

### 2. Streaming incremental XLSX (`100.000 linhas × 5 colunas` = `500.000 células`)

| Métrica | Resultado |
|---|---|
| Tamanho do arquivo `.xlsx` (comprimido) | `2.567.647 bytes` (~2,45 MiB) |
| Linhas processadas (`XlsxStreamReader`) | `100.000` linhas (`500.000` células) |
| Tempo total | `478.12 ms` |
| Throughput | **~209.153 linhas/s** |

> **Observação metodológica:** os números acima referem-se a documentos sintéticos em memória construídos pelo exemplo `benchmark.rs`, sem I/O de disco e com fontes Standard 14 no PDF. Em produção, tempos reais variam conforme disco, imagens raster de alta resolução, fontes TrueType grandes e `sharedStrings.xml`.

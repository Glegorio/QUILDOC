**English** · [Português](security.pt-BR.md)

# Security Model & Hardening (`quildoc`)

## Core Principle

Every external input—DOCX, XLSX, ZIP, XML, PNG/JPEG images, and TrueType/OpenType fonts—is treated as **untrusted data**. `quildoc` is designed to process user-uploaded office documents safely inside backend APIs, workers, CLI tools, and WebAssembly runtimes.

## Implemented Security Controls

### 1. Memory Safety & Zero External Binaries
- `#![forbid(unsafe_code)]` enforced across all 5 workspace crates (`quildoc-ir`, `quildoc-ooxml`, `quildoc-layout`, `quildoc-pdf`, `quildoc`).
- Zero C/C++ native libraries and zero external executables (no LibreOffice/Word subprocesses; VBA macros are never executed).
- No `unwrap()`, `expect()`, or `panic!()` in untrusted input parsing paths; all malformed inputs return typed `Result<_, Error>` values or non-fatal `Diagnostics`.

### 2. Archive & ZIP Bomb Protection (`SecurityLimits`)
`quildoc-ooxml` enforces configurable upper bounds on every opened package:

| Limit | Default | Threat Mitigated |
|---|---|---|
| `max_archive_bytes` | `64 MiB` | Unbounded input buffering from sequential streams |
| `max_entries` | `4,096` | Archive entry flooding / central directory exhaustion |
| `max_part_bytes` | `32 MiB` | Single-file decompression bomb (enforced via `Read::take`, never trusting declared ZIP headers alone) |
| `max_total_uncompressed_bytes` | `128 MiB` | Cumulative multi-part decompression DoS |
| `max_compression_ratio` | `100x` | High-ratio ZIP bombs (for parts >= 1 MiB) |
| `max_xml_depth` | `256` | Stack overflow / deeply nested XML DoS |
| `max_table_span` | `1,024` | Giant `<w:gridSpan>` / `row_span` table layout OOM |

### 3. Path Traversal Protection
All ZIP entry names and `.rels` targets are validated and normalized before reading:
- Rejects `..` parent traversal segments, leading `/` absolute paths, backslashes (`\`), and NUL bytes (`\0`) with `OoxmlError::InvalidPath`.

### 4. XML Security (XXE & Billion Laughs)
- Event-based XML parsing via `quick-xml` does **not** resolve external DTD entities (immune to XXE) and does **not** perform recursive entity expansion (immune to Billion Laughs).

### 5. Document IR & Layout Hardening
- `Stylesheet` detects `based_on` inheritance cycles (`CoreError::StyleInheritanceCycle`).
- `Document::validate()` rejects non-finite (`NaN`/`Infinity`) dimensions, negative margins/spacings, non-positive `line_height`, and out-of-range table spans (`1..=1_024`).
- `XlsxDateTime::from_excel_serial` bounds serial dates to valid Excel calendar bounds (`0.0..2_958_466.0`), preventing calendar arithmetic overflows.

### 6. Image & PDF Security (`quildoc-pdf`)
- **Dimension & pixel caps before allocation:** `MAX_IMAGE_DIMENSION = 16,384` px per axis, `MAX_IMAGE_PIXELS = 25,000,000` pixels total, and `MAX_DECODED_IMAGE_BYTES = 64 MiB` before allocating PNG decode buffers.
- **JPEG marker validation:** rejects `seg_len < 2`, truncated headers, and unsupported component counts (`!= 1, 3, 4`).
- **Safe PDF URI actions:** only `http://`, `https://`, and `mailto:` URIs without ASCII control characters are emitted as PDF `/Link` annotations. Dangerous schemes such as `javascript:`, `data:`, and `vbscript:` are blocked and reported via `DiagnosticCode::UnsupportedPdfFeature`.

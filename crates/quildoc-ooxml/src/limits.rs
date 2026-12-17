//! Configurable resource and security limits for untrusted OOXML inputs (RNF-003).

/// Configurable upper bounds enforced when reading untrusted OOXML archives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SecurityLimits {
    /// Maximum compressed archive size accepted when buffering from a sequential reader.
    /// Default: `64 MiB`.
    pub max_archive_bytes: u64,
    /// Maximum number of ZIP entries allowed in a package.
    /// Default: `4_096`.
    pub max_entries: usize,
    /// Maximum uncompressed size of any single part in bytes.
    /// Default: `32 MiB`.
    pub max_part_bytes: u64,
    /// Maximum cumulative uncompressed bytes read across all parts of a package.
    /// Default: `128 MiB`.
    pub max_total_uncompressed_bytes: u64,
    /// Maximum allowed decompression ratio (`uncompressed / compressed`) for parts
    /// larger than `1 MiB`, guarding against ZIP bombs.
    /// Default: `100`.
    pub max_compression_ratio: u64,
    /// Maximum XML element nesting depth.
    /// Default: `256`.
    pub max_xml_depth: usize,
    /// Maximum allowed table cell `gridSpan` / `row_span` accepted when parsing
    /// untrusted DOCX tables, guarding against OOM layout allocations.
    /// Default: `1_024`.
    pub max_table_span: u32,
}

impl Default for SecurityLimits {
    fn default() -> Self {
        Self {
            max_archive_bytes: 64 * 1024 * 1024,
            max_entries: 4_096,
            max_part_bytes: 32 * 1024 * 1024,
            max_total_uncompressed_bytes: 128 * 1024 * 1024,
            max_compression_ratio: 100,
            max_xml_depth: 256,
            max_table_span: 1_024,
        }
    }
}

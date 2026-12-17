//! Secure Open Packaging Conventions (OPC / ZIP) package reader and relationship resolver.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Seek};

use quick_xml::Reader;
use quick_xml::events::Event;
use zip::ZipArchive;

use crate::error::OoxmlError;
use crate::limits::SecurityLimits;
use crate::xml_util::{attr_value, local_name, push_depth};

/// Minimum uncompressed byte threshold before compression-ratio checks trigger,
/// avoiding false positives on tiny highly-compressible XML files.
const RATIO_CHECK_MIN_BYTES: u64 = 1024 * 1024;

/// A single OPC relationship entry from a `.rels` part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relationship {
    /// Relationship identifier (e.g. `rId1`).
    pub id: String,
    /// Relationship type URI.
    pub rel_type: String,
    /// Target URI or relative path.
    pub target: String,
    /// Whether `TargetMode="External"` was set.
    pub is_external: bool,
}

/// Collection of relationships parsed from a `.rels` file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Relationships {
    by_id: BTreeMap<String, Relationship>,
}

impl Relationships {
    /// Looks up a relationship by its `Id` (e.g. `rId1`).
    pub fn get(&self, id: &str) -> Option<&Relationship> {
        self.by_id.get(id)
    }

    /// Finds the first relationship matching `rel_type` (or ending with the given suffix).
    pub fn find_by_type_suffix(&self, suffix: &str) -> Option<&Relationship> {
        self.by_id
            .values()
            .find(|rel| rel.rel_type == suffix || rel.rel_type.ends_with(suffix))
    }

    /// Returns all relationships whose type matches or ends with `suffix`.
    pub fn all_by_type_suffix<'a>(
        &'a self,
        suffix: &'a str,
    ) -> impl Iterator<Item = &'a Relationship> {
        self.by_id
            .values()
            .filter(move |rel| rel.rel_type == suffix || rel.rel_type.ends_with(suffix))
    }
}

/// Content types parsed from `[Content_Types].xml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ContentTypes {
    defaults: BTreeMap<String, String>,
    overrides: BTreeMap<String, String>,
}

impl ContentTypes {
    /// Returns the MIME content type for a normalized part path, if declared.
    pub fn content_type_for(&self, part_path: &str) -> Option<&str> {
        if let Some(ct) = self.overrides.get(part_path) {
            return Some(ct.as_str());
        }
        let ext = part_path.rsplit('.').next()?.to_ascii_lowercase();
        self.defaults.get(&ext).map(String::as_str)
    }
}

/// Secure wrapper around an OOXML ZIP archive enforcing [`SecurityLimits`].
pub struct OoxmlPackage<R: Read + Seek> {
    archive: ZipArchive<R>,
    limits: SecurityLimits,
    total_read: u64,
    content_types: ContentTypes,
}

impl<'a> OoxmlPackage<Cursor<&'a [u8]>> {
    /// Opens an OOXML package directly from an in-memory byte slice.
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::SecurityLimitExceeded`] if `bytes` exceeds
    /// `limits.max_archive_bytes` or `limits.max_entries`, [`OoxmlError::InvalidPath`]
    /// if any ZIP entry contains path traversal or illegal characters, or
    /// [`OoxmlError::Zip`] / [`OoxmlError::Xml`] if the archive is malformed.
    pub fn from_bytes(bytes: &'a [u8], limits: SecurityLimits) -> Result<Self, OoxmlError> {
        if bytes.len() as u64 > limits.max_archive_bytes {
            return Err(OoxmlError::SecurityLimitExceeded {
                limit: "max_archive_bytes",
                details: format!(
                    "archive size {} exceeds limit {}",
                    bytes.len(),
                    limits.max_archive_bytes
                ),
            });
        }
        Self::open(Cursor::new(bytes), limits)
    }
}

impl<R: Read + Seek> OoxmlPackage<R> {
    /// Opens and validates an OOXML ZIP archive from a seekable reader.
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::Zip`] if the archive cannot be opened,
    /// [`OoxmlError::SecurityLimitExceeded`] if entry count or `[Content_Types].xml`
    /// exceeds `limits`, [`OoxmlError::InvalidPath`] if any entry path is unsafe,
    /// or [`OoxmlError::Xml`] if `[Content_Types].xml` is malformed.
    pub fn open(reader: R, limits: SecurityLimits) -> Result<Self, OoxmlError> {
        let mut archive = ZipArchive::new(reader)?;

        if archive.len() > limits.max_entries {
            return Err(OoxmlError::SecurityLimitExceeded {
                limit: "max_entries",
                details: format!(
                    "archive contains {} entries, exceeding limit {}",
                    archive.len(),
                    limits.max_entries
                ),
            });
        }

        // Validate every entry path upfront to reject path traversal immediately.
        for idx in 0..archive.len() {
            let entry = archive.by_index(idx)?;
            let raw_name = entry.name().to_owned();
            validate_zip_entry_path(&raw_name)?;
        }

        let mut pkg = Self {
            archive,
            limits,
            total_read: 0,
            content_types: ContentTypes::default(),
        };

        if let Some(ct_bytes) = pkg.read_part_optional("[Content_Types].xml")? {
            pkg.content_types = parse_content_types(&ct_bytes, pkg.limits.max_xml_depth)?;
        }

        Ok(pkg)
    }

    /// Returns the configured [`SecurityLimits`].
    pub const fn limits(&self) -> SecurityLimits {
        self.limits
    }

    /// Returns the parsed `[Content_Types].xml` registry.
    pub const fn content_types(&self) -> &ContentTypes {
        &self.content_types
    }

    /// Reads a required part by normalized path, enforcing all security limits.
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::MissingPart`] if `part_path` does not exist,
    /// [`OoxmlError::InvalidPath`] if `part_path` is unsafe,
    /// [`OoxmlError::SecurityLimitExceeded`] if size or compression ratio limits
    /// are exceeded, or [`OoxmlError::Zip`] / [`OoxmlError::Io`] on read failure.
    pub fn read_part(&mut self, part_path: &str) -> Result<Vec<u8>, OoxmlError> {
        self.read_part_optional(part_path)?
            .ok_or_else(|| OoxmlError::MissingPart {
                part: part_path.to_owned(),
            })
    }

    /// Reads an optional part by normalized path, returning `Ok(None)` if absent.
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::InvalidPath`] if `part_path` is unsafe,
    /// [`OoxmlError::SecurityLimitExceeded`] if part size, compression ratio, or
    /// cumulative uncompressed bytes exceed `limits`, or [`OoxmlError::Zip`] /
    /// [`OoxmlError::Io`] on decompression failure.
    pub fn read_part_optional(&mut self, part_path: &str) -> Result<Option<Vec<u8>>, OoxmlError> {
        let normalized = normalize_part_path(part_path)?;
        let entry = match self.archive.by_name(&normalized) {
            Ok(file) => file,
            Err(zip::result::ZipError::FileNotFound) => return Ok(None),
            Err(err) => return Err(OoxmlError::Zip(err)),
        };

        let compressed_size = entry.compressed_size();
        let declared_size = entry.size();
        if declared_size > self.limits.max_part_bytes {
            return Err(OoxmlError::SecurityLimitExceeded {
                limit: "max_part_bytes",
                details: format!(
                    "part '{normalized}' declares {declared_size} bytes, exceeding limit {}",
                    self.limits.max_part_bytes
                ),
            });
        }

        // Stream-read at most max_part_bytes + 1 so we never trust declared ZIP headers alone.
        let read_cap = self.limits.max_part_bytes.saturating_add(1);
        let mut limited = entry.take(read_cap);
        let mut buf = Vec::new();
        limited.read_to_end(&mut buf)?;

        let actual_size = buf.len() as u64;
        if actual_size > self.limits.max_part_bytes {
            return Err(OoxmlError::SecurityLimitExceeded {
                limit: "max_part_bytes",
                details: format!(
                    "part '{normalized}' uncompressed size exceeds limit {}",
                    self.limits.max_part_bytes
                ),
            });
        }

        // Guard against ZIP bombs via compression ratio on large parts.
        if actual_size >= RATIO_CHECK_MIN_BYTES {
            let effective_compressed = compressed_size.max(1);
            let ratio = actual_size / effective_compressed;
            if ratio > self.limits.max_compression_ratio {
                return Err(OoxmlError::SecurityLimitExceeded {
                    limit: "max_compression_ratio",
                    details: format!(
                        "part '{normalized}' compression ratio {ratio}x exceeds limit {}x",
                        self.limits.max_compression_ratio
                    ),
                });
            }
        }

        let new_total = self.total_read.saturating_add(actual_size);
        if new_total > self.limits.max_total_uncompressed_bytes {
            return Err(OoxmlError::SecurityLimitExceeded {
                limit: "max_total_uncompressed_bytes",
                details: format!(
                    "cumulative uncompressed bytes ({new_total}) exceeded limit {}",
                    self.limits.max_total_uncompressed_bytes
                ),
            });
        }
        self.total_read = new_total;

        Ok(Some(buf))
    }

    /// Reads the root package relationships (`_rels/.rels`).
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::Xml`] if `_rels/.rels` is malformed or
    /// [`OoxmlError::SecurityLimitExceeded`] if size or XML depth limits are exceeded.
    pub fn root_relationships(&mut self) -> Result<Relationships, OoxmlError> {
        let Some(bytes) = self.read_part_optional("_rels/.rels")? else {
            return Ok(Relationships::default());
        };
        parse_relationships(&bytes, "_rels/.rels", self.limits.max_xml_depth)
    }

    /// Reads the relationships part associated with `part_path` (e.g.
    /// `word/document.xml` -> `word/_rels/document.xml.rels`).
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::InvalidPath`] if `part_path` is unsafe,
    /// [`OoxmlError::Xml`] if the `.rels` XML is malformed, or
    /// [`OoxmlError::SecurityLimitExceeded`] if size or XML depth limits are exceeded.
    pub fn part_relationships(&mut self, part_path: &str) -> Result<Relationships, OoxmlError> {
        let rels_path = rels_path_for(part_path)?;
        let Some(bytes) = self.read_part_optional(&rels_path)? else {
            return Ok(Relationships::default());
        };
        parse_relationships(&bytes, &rels_path, self.limits.max_xml_depth)
    }

    /// Opens a part as a byte-limited sequential stream without buffering the
    /// entire decompressed part in memory (used for incremental XLSX streaming).
    #[cfg(feature = "xlsx")]
    pub(crate) fn open_part_stream(
        &mut self,
        part_path: &str,
    ) -> Result<std::io::Take<zip::read::ZipFile<'_, R>>, OoxmlError> {
        let normalized = normalize_part_path(part_path)?;
        let entry = match self.archive.by_name(&normalized) {
            Ok(file) => file,
            Err(zip::result::ZipError::FileNotFound) => {
                return Err(OoxmlError::MissingPart { part: normalized });
            }
            Err(err) => return Err(OoxmlError::Zip(err)),
        };

        let declared_size = entry.size();
        if declared_size > self.limits.max_part_bytes {
            return Err(OoxmlError::SecurityLimitExceeded {
                limit: "max_part_bytes",
                details: format!(
                    "part '{normalized}' declares {declared_size} bytes, exceeding limit {}",
                    self.limits.max_part_bytes
                ),
            });
        }

        if declared_size >= RATIO_CHECK_MIN_BYTES {
            let compressed = entry.compressed_size().max(1);
            let ratio = declared_size / compressed;
            if ratio > self.limits.max_compression_ratio {
                return Err(OoxmlError::SecurityLimitExceeded {
                    limit: "max_compression_ratio",
                    details: format!(
                        "part '{normalized}' compression ratio {ratio}x exceeds limit {}x",
                        self.limits.max_compression_ratio
                    ),
                });
            }
        }

        Ok(entry.take(self.limits.max_part_bytes.saturating_add(1)))
    }
}

/// Reads a sequential `Read` stream into memory up to `max_archive_bytes`.
#[cfg(feature = "docx")]
pub(crate) fn read_bounded_bytes<R: Read>(
    reader: R,
    max_archive_bytes: u64,
) -> Result<Vec<u8>, OoxmlError> {
    let cap = max_archive_bytes.saturating_add(1);
    let mut buf = Vec::new();
    reader.take(cap).read_to_end(&mut buf)?;
    if buf.len() as u64 > max_archive_bytes {
        return Err(OoxmlError::SecurityLimitExceeded {
            limit: "max_archive_bytes",
            details: format!("input stream exceeded limit of {max_archive_bytes} bytes"),
        });
    }
    Ok(buf)
}

/// Validates a raw ZIP entry name against path traversal and illegal characters.
pub(crate) fn validate_zip_entry_path(raw: &str) -> Result<(), OoxmlError> {
    if raw.is_empty() || raw.contains('\0') || raw.contains('\\') {
        return Err(OoxmlError::InvalidPath {
            path: raw.to_owned(),
            reason: "empty path, backslash, or NUL byte is not allowed".to_owned(),
        });
    }
    if raw.starts_with('/') {
        return Err(OoxmlError::InvalidPath {
            path: raw.to_owned(),
            reason: "absolute ZIP entry paths are not allowed".to_owned(),
        });
    }
    for segment in raw.split('/') {
        if segment == ".." {
            return Err(OoxmlError::InvalidPath {
                path: raw.to_owned(),
                reason: "parent directory traversal ('..') is not allowed".to_owned(),
            });
        }
    }
    Ok(())
}

/// Normalizes an OPC part path (strips leading `/`, rejects `..` and `\`).
pub(crate) fn normalize_part_path(path: &str) -> Result<String, OoxmlError> {
    if path.contains('\0') || path.contains('\\') {
        return Err(OoxmlError::InvalidPath {
            path: path.to_owned(),
            reason: "backslash or NUL byte is not allowed".to_owned(),
        });
    }
    let trimmed = path.trim_start_matches('/');
    let mut stack: Vec<&str> = Vec::new();
    for seg in trimmed.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if stack.pop().is_none() {
                    return Err(OoxmlError::InvalidPath {
                        path: path.to_owned(),
                        reason: "path escapes package root".to_owned(),
                    });
                }
            }
            normal => stack.push(normal),
        }
    }
    if stack.is_empty() {
        return Err(OoxmlError::InvalidPath {
            path: path.to_owned(),
            reason: "normalized part path is empty".to_owned(),
        });
    }
    Ok(stack.join("/"))
}

/// Resolves a relationship `target` relative to `base_part` (or package root if `base_part` is empty).
///
/// # Errors
///
/// Returns [`OoxmlError::InvalidPath`] if `target` contains backslashes, NUL
/// bytes, or attempts to traverse above the package root (`..`).
pub fn resolve_target(base_part: &str, target: &str) -> Result<String, OoxmlError> {
    if target.contains('\0') || target.contains('\\') {
        return Err(OoxmlError::InvalidPath {
            path: target.to_owned(),
            reason: "backslash or NUL byte in relationship target".to_owned(),
        });
    }
    if let Some(abs) = target.strip_prefix('/') {
        return normalize_part_path(abs);
    }
    let base_dir = match base_part.rfind('/') {
        Some(pos) => &base_part[..pos],
        None => "",
    };
    let joined = if base_dir.is_empty() {
        target.to_owned()
    } else {
        format!("{base_dir}/{target}")
    };
    normalize_part_path(&joined)
}

/// Computes the `.rels` path for a given normalized part path.
fn rels_path_for(part_path: &str) -> Result<String, OoxmlError> {
    let norm = normalize_part_path(part_path)?;
    match norm.rfind('/') {
        Some(pos) => {
            let dir = &norm[..pos];
            let file = &norm[pos + 1..];
            Ok(format!("{dir}/_rels/{file}.rels"))
        }
        None => Ok(format!("_rels/{norm}.rels")),
    }
}

fn parse_relationships(
    bytes: &[u8],
    part: &str,
    max_depth: usize,
) -> Result<Relationships, OoxmlError> {
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(true);

    let mut rels = Relationships::default();
    let mut buf = Vec::new();
    let mut depth = 0usize;

    loop {
        buf.clear();
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                push_depth(&mut depth, max_depth, part)?;
                if local_name(e.name().as_ref()) == b"Relationship" {
                    insert_relationship(&e, part, &mut rels)?;
                }
            }
            Ok(Event::Empty(e)) => {
                if local_name(e.name().as_ref()) == b"Relationship" {
                    insert_relationship(&e, part, &mut rels)?;
                }
            }
            Ok(Event::End(_)) => {
                depth = depth.saturating_sub(1);
            }
            Ok(Event::Eof) => break,
            Err(source) => {
                return Err(OoxmlError::Xml {
                    part: part.to_owned(),
                    source,
                });
            }
            _ => {}
        }
    }

    Ok(rels)
}

fn insert_relationship(
    e: &quick_xml::events::BytesStart<'_>,
    part: &str,
    rels: &mut Relationships,
) -> Result<(), OoxmlError> {
    let id = attr_value(e, b"Id", part)?;
    let rel_type = attr_value(e, b"Type", part)?;
    let target = attr_value(e, b"Target", part)?;
    let target_mode = attr_value(e, b"TargetMode", part)?;

    if let (Some(id), Some(rel_type), Some(target)) = (id, rel_type, target) {
        let is_external = target_mode
            .as_deref()
            .is_some_and(|m| m.eq_ignore_ascii_case("External"));
        rels.by_id.insert(
            id.clone(),
            Relationship {
                id,
                rel_type,
                target,
                is_external,
            },
        );
    }
    Ok(())
}

fn parse_content_types(bytes: &[u8], max_depth: usize) -> Result<ContentTypes, OoxmlError> {
    const PART: &str = "[Content_Types].xml";
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(true);

    let mut ct = ContentTypes::default();
    let mut buf = Vec::new();
    let mut depth = 0usize;

    loop {
        buf.clear();
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                push_depth(&mut depth, max_depth, PART)?;
                record_content_type(&e, PART, &mut ct)?;
            }
            Ok(Event::Empty(e)) => {
                record_content_type(&e, PART, &mut ct)?;
            }
            Ok(Event::End(_)) => {
                depth = depth.saturating_sub(1);
            }
            Ok(Event::Eof) => break,
            Err(source) => {
                return Err(OoxmlError::Xml {
                    part: PART.to_owned(),
                    source,
                });
            }
            _ => {}
        }
    }

    Ok(ct)
}

fn record_content_type(
    e: &quick_xml::events::BytesStart<'_>,
    part: &str,
    ct: &mut ContentTypes,
) -> Result<(), OoxmlError> {
    match local_name(e.name().as_ref()) {
        b"Default" => {
            if let (Some(ext), Some(mime)) = (
                attr_value(e, b"Extension", part)?,
                attr_value(e, b"ContentType", part)?,
            ) {
                ct.defaults.insert(ext.to_ascii_lowercase(), mime);
            }
        }
        b"Override" => {
            if let (Some(part_name), Some(mime)) = (
                attr_value(e, b"PartName", part)?,
                attr_value(e, b"ContentType", part)?,
            ) && let Ok(norm) = normalize_part_path(&part_name)
            {
                ct.overrides.insert(norm, mime);
            }
        }
        _ => {}
    }
    Ok(())
}

//! Internal helpers for namespace-tolerant, depth-limited `quick-xml` parsing.

use quick_xml::events::BytesStart;

use crate::error::OoxmlError;

/// Returns the XML local name (stripping any namespace prefix like `w:` or `r:`).
pub(crate) fn local_name(name: &[u8]) -> &[u8] {
    match name.iter().rposition(|&b| b == b':') {
        Some(pos) => &name[pos + 1..],
        None => name,
    }
}

/// Finds an attribute by its local name (ignoring namespace prefix) and returns
/// its unescaped UTF-8 value.
pub(crate) fn attr_value(
    start: &BytesStart<'_>,
    expected_local: &[u8],
    part: &str,
) -> Result<Option<String>, OoxmlError> {
    for attr_res in start.attributes() {
        let attr = attr_res.map_err(|err| OoxmlError::Xml {
            part: part.to_owned(),
            source: quick_xml::Error::InvalidAttr(err),
        })?;
        if local_name(attr.key.as_ref()) == expected_local {
            let decoded = attr.unescape_value().map_err(|source| OoxmlError::Xml {
                part: part.to_owned(),
                source,
            })?;
            return Ok(Some(decoded.into_owned()));
        }
    }
    Ok(None)
}

/// Checks and increments XML nesting depth against `max_depth`.
pub(crate) fn push_depth(
    depth: &mut usize,
    max_depth: usize,
    part: &str,
) -> Result<(), OoxmlError> {
    *depth += 1;
    if *depth > max_depth {
        return Err(OoxmlError::SecurityLimitExceeded {
            limit: "max_xml_depth",
            details: format!("XML nesting depth exceeded {max_depth} in '{part}'"),
        });
    }
    Ok(())
}

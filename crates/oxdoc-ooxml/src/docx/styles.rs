//! Parsing of `word/styles.xml`, `word/numbering.xml`, and `docProps/core.xml`.

use std::collections::BTreeMap;

use oxdoc_core::{
    Alignment, Color, ListKind, Metadata, ParagraphStyle, Pt, Style, Stylesheet, TextStyle,
    UnderlineStyle,
};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use crate::error::OoxmlError;
use crate::xml_util::{attr_value, local_name, push_depth};

/// Mapping from OOXML `numId` to [`ListKind`] (`Ordered` or `Unordered`).
#[derive(Debug, Default)]
pub(crate) struct NumberingMap {
    num_to_kind: BTreeMap<String, ListKind>,
}

impl NumberingMap {
    pub(crate) fn kind_for(&self, num_id: &str) -> ListKind {
        self.num_to_kind
            .get(num_id)
            .copied()
            .unwrap_or(ListKind::Unordered)
    }
}

/// Parses `docProps/core.xml` into [`Metadata`].
pub(crate) fn parse_core_properties(
    bytes: &[u8],
    part: &str,
    max_depth: usize,
) -> Result<Metadata, OoxmlError> {
    let mut reader = Reader::from_reader(bytes);
    let mut buf = Vec::new();
    let mut depth = 0usize;
    let mut meta = Metadata::new();
    let mut current_field: Option<&'static str> = None;

    loop {
        buf.clear();
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                push_depth(&mut depth, max_depth, part)?;
                current_field = match local_name(e.name().as_ref()) {
                    b"title" => Some("title"),
                    b"creator" => Some("author"),
                    b"subject" => Some("subject"),
                    b"language" => Some("language"),
                    b"keywords" => Some("keywords"),
                    _ => None,
                };
            }
            Ok(Event::Text(e)) => {
                if let Some(field) = current_field {
                    let text = e.unescape().map_err(|source| OoxmlError::Xml {
                        part: part.to_owned(),
                        source,
                    })?;
                    let trimmed = text.trim();
                    if !trimmed.is_empty() {
                        match field {
                            "title" => meta.title = Some(trimmed.to_owned()),
                            "author" => meta.author = Some(trimmed.to_owned()),
                            "subject" => meta.subject = Some(trimmed.to_owned()),
                            "language" => meta.language = Some(trimmed.to_owned()),
                            "keywords" => {
                                meta.keywords = trimmed
                                    .split([',', ';'])
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                    .map(ToOwned::to_owned)
                                    .collect();
                            }
                            _ => {}
                        }
                    }
                }
            }
            Ok(Event::End(_)) => {
                depth = depth.saturating_sub(1);
                current_field = None;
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

    Ok(meta)
}

/// Parses `word/numbering.xml` into a [`NumberingMap`].
pub(crate) fn parse_numbering(
    bytes: &[u8],
    part: &str,
    max_depth: usize,
) -> Result<NumberingMap, OoxmlError> {
    let mut reader = Reader::from_reader(bytes);
    let mut buf = Vec::new();
    let mut depth = 0usize;

    let mut abstract_kinds: BTreeMap<String, ListKind> = BTreeMap::new();
    let mut num_to_abstract: BTreeMap<String, String> = BTreeMap::new();

    let mut current_abstract: Option<String> = None;
    let mut current_num: Option<String> = None;

    loop {
        buf.clear();
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                push_depth(&mut depth, max_depth, part)?;
                handle_numbering_tag(
                    &e,
                    part,
                    &mut current_abstract,
                    &mut current_num,
                    &mut abstract_kinds,
                    &mut num_to_abstract,
                )?;
            }
            Ok(Event::Empty(e)) => {
                handle_numbering_tag(
                    &e,
                    part,
                    &mut current_abstract,
                    &mut current_num,
                    &mut abstract_kinds,
                    &mut num_to_abstract,
                )?;
            }
            Ok(Event::End(e)) => {
                depth = depth.saturating_sub(1);
                match local_name(e.name().as_ref()) {
                    b"abstractNum" => current_abstract = None,
                    b"num" => current_num = None,
                    _ => {}
                }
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

    let mut num_to_kind = BTreeMap::new();
    for (num_id, abs_id) in num_to_abstract {
        if let Some(&kind) = abstract_kinds.get(&abs_id) {
            num_to_kind.insert(num_id, kind);
        }
    }

    Ok(NumberingMap { num_to_kind })
}

fn handle_numbering_tag(
    e: &BytesStart<'_>,
    part: &str,
    current_abstract: &mut Option<String>,
    current_num: &mut Option<String>,
    abstract_kinds: &mut BTreeMap<String, ListKind>,
    num_to_abstract: &mut BTreeMap<String, String>,
) -> Result<(), OoxmlError> {
    match local_name(e.name().as_ref()) {
        b"abstractNum" => {
            *current_abstract = attr_value(e, b"abstractNumId", part)?;
        }
        b"numFmt" => {
            if let Some(abs_id) = current_abstract.as_ref()
                && !abstract_kinds.contains_key(abs_id)
                && let Some(val) = attr_value(e, b"val", part)?
            {
                let kind = if val.eq_ignore_ascii_case("bullet") {
                    ListKind::Unordered
                } else {
                    ListKind::Ordered
                };
                abstract_kinds.insert(abs_id.clone(), kind);
            }
        }
        b"num" => {
            *current_num = attr_value(e, b"numId", part)?;
        }
        b"abstractNumId" => {
            if let Some(num_id) = current_num.as_ref()
                && let Some(val) = attr_value(e, b"val", part)?
            {
                num_to_abstract.insert(num_id.clone(), val);
            }
        }
        _ => {}
    }
    Ok(())
}

/// Parses `word/styles.xml` into an [`oxdoc_core::Stylesheet`].
pub(crate) fn parse_styles(
    bytes: &[u8],
    part: &str,
    max_depth: usize,
) -> Result<Stylesheet, OoxmlError> {
    let mut reader = Reader::from_reader(bytes);
    let mut buf = Vec::new();
    let mut depth = 0usize;
    let mut stylesheet = Stylesheet::new();

    let mut current: Option<Style> = None;
    let mut in_paragraph_props = false;
    let mut in_run_props = false;

    loop {
        buf.clear();
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                push_depth(&mut depth, max_depth, part)?;
                let qname = e.name();
                let name = local_name(qname.as_ref());
                match name {
                    b"style" => {
                        if let Some(id) = attr_value(&e, b"styleId", part)? {
                            current = Some(Style::new(id.clone(), id));
                        }
                    }
                    b"pPr" if current.is_some() => in_paragraph_props = true,
                    b"rPr" if current.is_some() => in_run_props = true,
                    _ => apply_style_element(
                        &e,
                        part,
                        current.as_mut(),
                        in_paragraph_props,
                        in_run_props,
                    )?,
                }
            }
            Ok(Event::Empty(e)) => {
                apply_style_element(&e, part, current.as_mut(), in_paragraph_props, in_run_props)?;
            }
            Ok(Event::End(e)) => {
                depth = depth.saturating_sub(1);
                match local_name(e.name().as_ref()) {
                    b"style" => {
                        if let Some(style) = current.take() {
                            stylesheet.insert(style);
                        }
                        in_paragraph_props = false;
                        in_run_props = false;
                    }
                    b"pPr" => in_paragraph_props = false,
                    b"rPr" => in_run_props = false,
                    _ => {}
                }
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

    Ok(stylesheet)
}

fn apply_style_element(
    e: &BytesStart<'_>,
    part: &str,
    current: Option<&mut Style>,
    in_paragraph_props: bool,
    in_run_props: bool,
) -> Result<(), OoxmlError> {
    let Some(style) = current else {
        return Ok(());
    };
    let qname = e.name();
    let name = local_name(qname.as_ref());
    if !in_paragraph_props && !in_run_props {
        match name {
            b"name" => {
                if let Some(val) = attr_value(e, b"val", part)? {
                    style.name = val;
                }
            }
            b"basedOn" => {
                if let Some(val) = attr_value(e, b"val", part)? {
                    style.based_on = Some(val.into());
                }
            }
            _ => {}
        }
    } else if in_run_props {
        apply_rpr_element(e, part, &mut style.text)?;
    } else if in_paragraph_props {
        apply_ppr_element(e, part, &mut style.paragraph)?;
    }
    Ok(())
}

/// Applies a single OOXML `<w:rPr>` child element to a [`TextStyle`].
pub(crate) fn apply_rpr_element(
    e: &BytesStart<'_>,
    part: &str,
    style: &mut TextStyle,
) -> Result<(), OoxmlError> {
    match local_name(e.name().as_ref()) {
        b"rFonts" => {
            let font = attr_value(e, b"ascii", part)?
                .or(attr_value(e, b"hAnsi", part)?)
                .or(attr_value(e, b"cs", part)?);
            if let Some(family) = font {
                style.font_family = Some(family);
            }
        }
        b"sz" => {
            if let Some(val) = attr_value(e, b"val", part)?
                && let Ok(half_pts) = val.parse::<u32>()
            {
                style.font_size = Some(Pt::from_half_points(half_pts));
            }
        }
        b"b" => {
            style.bold = Some(parse_ooxml_bool(attr_value(e, b"val", part)?.as_deref()));
        }
        b"i" => {
            style.italic = Some(parse_ooxml_bool(attr_value(e, b"val", part)?.as_deref()));
        }
        b"u" => {
            let val = attr_value(e, b"val", part)?;
            style.underline = Some(match val.as_deref() {
                Some("none") => UnderlineStyle::None,
                Some("double") => UnderlineStyle::Double,
                _ => UnderlineStyle::Single,
            });
        }
        b"color" => {
            if let Some(val) = attr_value(e, b"val", part)?
                && !val.eq_ignore_ascii_case("auto")
                && let Some(color) = Color::from_hex(&val)
            {
                style.color = Some(color);
            }
        }
        _ => {}
    }
    Ok(())
}

/// Applies a single OOXML `<w:pPr>` child element to a [`ParagraphStyle`].
pub(crate) fn apply_ppr_element(
    e: &BytesStart<'_>,
    part: &str,
    style: &mut ParagraphStyle,
) -> Result<(), OoxmlError> {
    match local_name(e.name().as_ref()) {
        b"jc" => {
            if let Some(val) = attr_value(e, b"val", part)? {
                style.alignment = match val.as_str() {
                    "left" | "start" => Some(Alignment::Left),
                    "center" => Some(Alignment::Center),
                    "right" | "end" => Some(Alignment::Right),
                    "both" | "distribute" => Some(Alignment::Justify),
                    _ => None,
                };
            }
        }
        b"spacing" => {
            if let Some(before) = attr_value(e, b"before", part)?
                && let Ok(twips) = before.parse::<i32>()
            {
                style.space_before = Some(Pt::from_twips(twips));
            }
            if let Some(after) = attr_value(e, b"after", part)?
                && let Ok(twips) = after.parse::<i32>()
            {
                style.space_after = Some(Pt::from_twips(twips));
            }
            if let Some(line) = attr_value(e, b"line", part)?
                && let Ok(val) = line.parse::<i32>()
                && val > 0
            {
                let rule = attr_value(e, b"lineRule", part)?;
                if rule.is_none() || rule.as_deref() == Some("auto") {
                    #[allow(clippy::cast_precision_loss)]
                    {
                        style.line_height = Some(val as f32 / 240.0);
                    }
                }
            }
        }
        b"ind" => {
            if let Some(left) = attr_value(e, b"left", part)?.or(attr_value(e, b"start", part)?)
                && let Ok(twips) = left.parse::<i32>()
            {
                style.indent_left = Some(Pt::from_twips(twips));
            }
            if let Some(right) = attr_value(e, b"right", part)?.or(attr_value(e, b"end", part)?)
                && let Ok(twips) = right.parse::<i32>()
            {
                style.indent_right = Some(Pt::from_twips(twips));
            }
            if let Some(first) = attr_value(e, b"firstLine", part)?
                && let Ok(twips) = first.parse::<i32>()
            {
                style.indent_first_line = Some(Pt::from_twips(twips));
            } else if let Some(hanging) = attr_value(e, b"hanging", part)?
                && let Ok(twips) = hanging.parse::<i32>()
            {
                style.indent_first_line = Some(-Pt::from_twips(twips));
            }
        }
        b"keepLines" => {
            style.keep_together = Some(parse_ooxml_bool(attr_value(e, b"val", part)?.as_deref()));
        }
        b"keepNext" => {
            style.keep_with_next = Some(parse_ooxml_bool(attr_value(e, b"val", part)?.as_deref()));
        }
        _ => {}
    }
    Ok(())
}

/// Parses OOXML toggle booleans (`<w:b/>` => `true`, `val="0"`/`"false"` => `false`).
pub(crate) fn parse_ooxml_bool(val: Option<&str>) -> bool {
    match val {
        None => true,
        Some(v) => !(v == "0" || v.eq_ignore_ascii_case("false") || v.eq_ignore_ascii_case("off")),
    }
}

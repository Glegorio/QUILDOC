//! Streaming DOCX reader converting OOXML packages into `quildoc_ir::Document`.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Seek};

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use quildoc_ir::{
    Block, Border, Borders, Color, Diagnostic, DiagnosticCode, Diagnostics, Document,
    DocumentReader, HeaderFooter, ImageFormat, Inline, InlineImage, LineBreak, Link, List,
    ListItem, Margins, Orientation, PageSetup, Paragraph, Pt, ReadOutput, ResourceId, Section,
    Table, TableCell, TableRow, TextRun, VerticalAlignment,
};

use crate::docx::styles::{
    NumberingMap, apply_ppr_element, apply_rpr_element, parse_core_properties, parse_numbering,
    parse_styles,
};
use crate::error::OoxmlError;
use crate::limits::SecurityLimits;
use crate::package::{OoxmlPackage, Relationships, read_bounded_bytes, resolve_target};
use crate::xml_util::{attr_value, local_name, push_depth};

const REL_OFFICE_DOCUMENT: &str = "/officeDocument";
const REL_CORE_PROPERTIES: &str = "/metadata/core-properties";
const REL_STYLES: &str = "/styles";
const REL_NUMBERING: &str = "/numbering";

/// Reader for Office Open XML `WordprocessingML` (`.docx`) documents.
pub struct DocxReader;

impl DocumentReader for DocxReader {
    type Error = OoxmlError;

    /// Reads a DOCX document from any sequential [`Read`] stream using default [`SecurityLimits`].
    ///
    /// Because ZIP archives require random access, this method buffers the stream
    /// into memory up to [`SecurityLimits::max_archive_bytes`]. When you already
    /// have a seekable stream (such as `std::fs::File`) or a byte slice, prefer
    /// [`DocxReader::read_seek`] or [`DocxReader::read_bytes`].
    fn read<R: Read>(reader: R) -> Result<ReadOutput, Self::Error> {
        let limits = SecurityLimits::default();
        let bytes = read_bounded_bytes(reader, limits.max_archive_bytes)?;
        Self::read_bytes_with_limits(&bytes, limits)
    }
}

impl DocxReader {
    /// Opens and reads a `.docx` file from a filesystem path using default [`SecurityLimits`].
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::Io`] if the file cannot be opened, or another
    /// [`OoxmlError`] if the package is invalid or exceeds default security limits.
    pub fn open(path: impl AsRef<std::path::Path>) -> Result<ReadOutput, OoxmlError> {
        Self::open_with_limits(path, SecurityLimits::default())
    }

    /// Opens and reads a `.docx` file from a filesystem path with custom [`SecurityLimits`].
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::Io`] if the file cannot be opened,
    /// [`OoxmlError::SecurityLimitExceeded`] if `limits` are breached, or
    /// [`OoxmlError::Zip`] / [`OoxmlError::Xml`] / [`OoxmlError::InvalidPath`] on invalid content.
    pub fn open_with_limits(
        path: impl AsRef<std::path::Path>,
        limits: SecurityLimits,
    ) -> Result<ReadOutput, OoxmlError> {
        let file = std::fs::File::open(path)?;
        Self::read_seek_with_limits(file, limits)
    }

    /// Reads a DOCX document from a seekable reader using default [`SecurityLimits`].
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError`] if the ZIP archive or XML parts are invalid, a
    /// required part is missing, or default security limits are exceeded.
    pub fn read_seek<R: Read + Seek>(reader: R) -> Result<ReadOutput, OoxmlError> {
        Self::read_seek_with_limits(reader, SecurityLimits::default())
    }

    /// Reads a DOCX document from a seekable reader with custom [`SecurityLimits`].
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::SecurityLimitExceeded`] if `limits` are breached,
    /// [`OoxmlError::InvalidPath`] on unsafe paths, or [`OoxmlError::Zip`] /
    /// [`OoxmlError::Xml`] / [`OoxmlError::MissingPart`] on malformed archives.
    pub fn read_seek_with_limits<R: Read + Seek>(
        reader: R,
        limits: SecurityLimits,
    ) -> Result<ReadOutput, OoxmlError> {
        let mut pkg = OoxmlPackage::open(reader, limits)?;
        parse_docx_package(&mut pkg)
    }

    /// Reads a DOCX document directly from an in-memory byte slice using default [`SecurityLimits`].
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError`] if `bytes` is not a valid `.docx` package or
    /// exceeds default security limits.
    pub fn read_bytes(bytes: &[u8]) -> Result<ReadOutput, OoxmlError> {
        Self::read_bytes_with_limits(bytes, SecurityLimits::default())
    }

    /// Reads a DOCX document from an in-memory byte slice with custom [`SecurityLimits`].
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::SecurityLimitExceeded`] if `limits` are breached,
    /// or [`OoxmlError::Zip`] / [`OoxmlError::Xml`] / [`OoxmlError::InvalidPath`] on invalid input.
    pub fn read_bytes_with_limits(
        bytes: &[u8],
        limits: SecurityLimits,
    ) -> Result<ReadOutput, OoxmlError> {
        let mut pkg = OoxmlPackage::from_bytes(bytes, limits)?;
        parse_docx_package(&mut pkg)
    }

    /// Reads a DOCX document from a sequential stream with custom [`SecurityLimits`].
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::SecurityLimitExceeded`] if the stream exceeds
    /// `limits.max_archive_bytes` or any inner part breaches `limits`, or
    /// [`OoxmlError::Io`] / [`OoxmlError::Zip`] / [`OoxmlError::Xml`] on failure.
    pub fn read_with_limits<R: Read>(
        reader: R,
        limits: SecurityLimits,
    ) -> Result<ReadOutput, OoxmlError> {
        let bytes = read_bounded_bytes(reader, limits.max_archive_bytes)?;
        let mut pkg = OoxmlPackage::open(Cursor::new(bytes), limits)?;
        parse_docx_package(&mut pkg)
    }
}

struct DocxContext<'a, R: Read + Seek> {
    pkg: &'a mut OoxmlPackage<R>,
    document: Document,
    diagnostics: Diagnostics,
    numbering: NumberingMap,
    image_cache: BTreeMap<String, ResourceId>,
}

impl<R: Read + Seek> DocxContext<'_, R> {
    fn load_image(
        &mut self,
        base_part: &str,
        rels: &Relationships,
        rel_id: &str,
    ) -> Result<Option<ResourceId>, OoxmlError> {
        let Some(rel) = rels.get(rel_id) else {
            self.diagnostics.push(
                Diagnostic::warning(
                    DiagnosticCode::UnsupportedImage,
                    format!("image relationship '{rel_id}' not found"),
                )
                .with_location(base_part),
            );
            return Ok(None);
        };
        if rel.is_external {
            self.diagnostics.push(
                Diagnostic::warning(
                    DiagnosticCode::UnsupportedImage,
                    format!("external linked image '{}' is not embedded", rel.target),
                )
                .with_location(base_part),
            );
            return Ok(None);
        }

        let target_path = resolve_target(base_part, &rel.target)?;
        if let Some(&cached) = self.image_cache.get(&target_path) {
            return Ok(Some(cached));
        }

        let Some(format) = detect_image_format(&target_path, self.pkg.content_types()) else {
            self.diagnostics.push(
                Diagnostic::warning(
                    DiagnosticCode::UnsupportedImage,
                    format!("unsupported image format at '{target_path}'"),
                )
                .with_location(base_part),
            );
            return Ok(None);
        };

        let Some(bytes) = self.pkg.read_part_optional(&target_path)? else {
            self.diagnostics.push(
                Diagnostic::warning(
                    DiagnosticCode::UnsupportedImage,
                    format!("referenced image part '{target_path}' is missing"),
                )
                .with_location(base_part),
            );
            return Ok(None);
        };

        let id = self.document.resources.insert_image_with_metadata(
            format,
            bytes,
            None,
            None,
            Some(target_path.clone()),
        );
        self.image_cache.insert(target_path, id);
        Ok(Some(id))
    }
}

fn detect_image_format(
    path: &str,
    content_types: &crate::package::ContentTypes,
) -> Option<ImageFormat> {
    if let Some(ct) = content_types.content_type_for(path) {
        if ct.eq_ignore_ascii_case("image/png") {
            return Some(ImageFormat::Png);
        }
        if ct.eq_ignore_ascii_case("image/jpeg") || ct.eq_ignore_ascii_case("image/jpg") {
            return Some(ImageFormat::Jpeg);
        }
        if ct.eq_ignore_ascii_case("image/webp") {
            return Some(ImageFormat::WebP);
        }
        if ct.eq_ignore_ascii_case("image/svg+xml") {
            return Some(ImageFormat::Svg);
        }
    }
    let ext = path.rsplit('.').next()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some(ImageFormat::Png),
        "jpg" | "jpeg" => Some(ImageFormat::Jpeg),
        "webp" => Some(ImageFormat::WebP),
        "svg" => Some(ImageFormat::Svg),
        _ => None,
    }
}

fn parse_docx_package<R: Read + Seek>(pkg: &mut OoxmlPackage<R>) -> Result<ReadOutput, OoxmlError> {
    let max_depth = pkg.limits().max_xml_depth;
    let root_rels = pkg.root_relationships()?;

    let doc_part = root_rels
        .find_by_type_suffix(REL_OFFICE_DOCUMENT)
        .map(|rel| resolve_target("", &rel.target))
        .transpose()?
        .unwrap_or_else(|| "word/document.xml".to_owned());

    let doc_bytes = pkg.read_part(&doc_part)?;
    let doc_rels = pkg.part_relationships(&doc_part)?;

    let mut document = Document::new();

    // Parse core metadata if present.
    if let Some(core_rel) = root_rels.find_by_type_suffix(REL_CORE_PROPERTIES)
        && !core_rel.is_external
    {
        let core_path = resolve_target("", &core_rel.target)?;
        if let Some(core_bytes) = pkg.read_part_optional(&core_path)? {
            document.metadata = parse_core_properties(&core_bytes, &core_path, max_depth)?;
        }
    }

    // Parse styles.xml if present.
    if let Some(styles_rel) = doc_rels.find_by_type_suffix(REL_STYLES)
        && !styles_rel.is_external
    {
        let styles_path = resolve_target(&doc_part, &styles_rel.target)?;
        if let Some(styles_bytes) = pkg.read_part_optional(&styles_path)? {
            document.stylesheet = parse_styles(&styles_bytes, &styles_path, max_depth)?;
        }
    }

    // Parse numbering.xml if present.
    let numbering = if let Some(num_rel) = doc_rels.find_by_type_suffix(REL_NUMBERING)
        && !num_rel.is_external
    {
        let num_path = resolve_target(&doc_part, &num_rel.target)?;
        if let Some(num_bytes) = pkg.read_part_optional(&num_path)? {
            parse_numbering(&num_bytes, &num_path, max_depth)?
        } else {
            NumberingMap::default()
        }
    } else {
        NumberingMap::default()
    };

    let mut ctx = DocxContext {
        pkg,
        document,
        diagnostics: Diagnostics::new(),
        numbering,
        image_cache: BTreeMap::new(),
    };

    let parsed = parse_story_xml(&doc_bytes, &doc_part, &doc_rels, &mut ctx, true)?;

    // Build all parsed sections (supports multi-section Portrait/Landscape documents).
    for parsed_sec in parsed.sections {
        let mut section = Section::new(parsed_sec.page_setup.unwrap_or_else(PageSetup::a4));
        section.blocks = parsed_sec.blocks;

        if let Some(hdr_rid) = parsed_sec.header_rel_id
            && let Some(rel) = doc_rels.get(&hdr_rid)
            && !rel.is_external
        {
            let hdr_path = resolve_target(&doc_part, &rel.target)?;
            if let Some(hdr_bytes) = ctx.pkg.read_part_optional(&hdr_path)? {
                let hdr_rels = ctx.pkg.part_relationships(&hdr_path)?;
                let hdr_story = parse_story_xml(&hdr_bytes, &hdr_path, &hdr_rels, &mut ctx, false)?;
                section.header = Some(HeaderFooter {
                    blocks: hdr_story
                        .sections
                        .into_iter()
                        .flat_map(|s| s.blocks)
                        .collect(),
                });
            }
        }

        if let Some(ftr_rid) = parsed_sec.footer_rel_id
            && let Some(rel) = doc_rels.get(&ftr_rid)
            && !rel.is_external
        {
            let ftr_path = resolve_target(&doc_part, &rel.target)?;
            if let Some(ftr_bytes) = ctx.pkg.read_part_optional(&ftr_path)? {
                let ftr_rels = ctx.pkg.part_relationships(&ftr_path)?;
                let ftr_story = parse_story_xml(&ftr_bytes, &ftr_path, &ftr_rels, &mut ctx, false)?;
                section.footer = Some(HeaderFooter {
                    blocks: ftr_story
                        .sections
                        .into_iter()
                        .flat_map(|s| s.blocks)
                        .collect(),
                });
            }
        }

        ctx.document.push_section(section);
    }

    Ok(ReadOutput {
        document: ctx.document,
        diagnostics: ctx.diagnostics,
    })
}

struct ParsedSection {
    blocks: Vec<Block>,
    page_setup: Option<PageSetup>,
    header_rel_id: Option<String>,
    footer_rel_id: Option<String>,
}

struct ParsedStory {
    sections: Vec<ParsedSection>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VMergeState {
    None,
    Restart,
    Continue,
}

struct RawTableCell {
    cell: TableCell,
    v_merge: VMergeState,
}

struct RawTableRow {
    is_header: bool,
    cells: Vec<RawTableCell>,
}

struct TableBuilder {
    column_widths: Vec<Pt>,
    borders: Borders,
    rows: Vec<RawTableRow>,
}

impl TableBuilder {
    fn new() -> Self {
        Self {
            column_widths: Vec::new(),
            borders: Borders::none(),
            rows: Vec::new(),
        }
    }

    /// Finalizes OOXML `vMerge` (`restart` / `continue`) into `row_span` values
    /// and removes continued placeholder cells so the resulting [`Table`] is clean.
    fn finish(self) -> Table {
        let row_count = self.rows.len();
        let mut grid_cells: Vec<Vec<Option<TableCell>>> = Vec::with_capacity(row_count);
        let mut active_vmerge: BTreeMap<usize, (usize, usize)> = BTreeMap::new();

        for (r_idx, raw_row) in self.rows.into_iter().enumerate() {
            let mut row_out: Vec<Option<TableCell>> = Vec::with_capacity(raw_row.cells.len());
            let mut col_cursor = 0usize;

            for raw_cell in raw_row.cells {
                let span = raw_cell.cell.col_span.max(1) as usize;
                match raw_cell.v_merge {
                    VMergeState::Restart => {
                        let c_idx = row_out.len();
                        row_out.push(Some(raw_cell.cell));
                        active_vmerge.insert(col_cursor, (r_idx, c_idx));
                    }
                    VMergeState::Continue => {
                        if let Some(&(origin_r, origin_c)) = active_vmerge.get(&col_cursor)
                            && let Some(Some(origin_cell)) = grid_cells
                                .get_mut(origin_r)
                                .and_then(|r| r.get_mut(origin_c))
                        {
                            origin_cell.row_span = origin_cell.row_span.saturating_add(1);
                        }
                        row_out.push(None);
                    }
                    VMergeState::None => {
                        active_vmerge.remove(&col_cursor);
                        row_out.push(Some(raw_cell.cell));
                    }
                }
                col_cursor += span;
            }

            grid_cells.push(row_out);
        }

        let mut table = Table::new();
        table.column_widths = self.column_widths;
        table.style.borders = self.borders;
        for (row_cells, is_header_flag) in grid_cells.into_iter().zip(std::iter::repeat(false)) {
            let _ = is_header_flag;
            let cells: Vec<TableCell> = row_cells.into_iter().flatten().collect();
            table.push_row(TableRow {
                is_header: false,
                cells,
            });
        }
        table
    }
}

struct ParagraphState {
    paragraph: Paragraph,
    list_num_id: Option<String>,
    list_level: u8,
    has_page_break_after: bool,
}

impl ParagraphState {
    fn new() -> Self {
        Self {
            paragraph: Paragraph::new(),
            list_num_id: None,
            list_level: 0,
            has_page_break_after: false,
        }
    }
}

struct DrawingState {
    width: Option<Pt>,
    height: Option<Pt>,
    alt_text: Option<String>,
    embed_rel_id: Option<String>,
}

impl DrawingState {
    const fn new() -> Self {
        Self {
            width: None,
            height: None,
            alt_text: None,
            embed_rel_id: None,
        }
    }
}

#[allow(clippy::struct_excessive_bools)]
struct StoryParser {
    completed_sections: Vec<ParsedSection>,
    blocks: Vec<Block>,
    page_setup: Option<PageSetup>,
    header_rel_id: Option<String>,
    footer_rel_id: Option<String>,
    in_sect_pr: bool,
    pending_section_end: bool,

    // Active table stack (supports nested tables cleanly).
    table_stack: Vec<TableBuilder>,
    row_is_header: Vec<bool>,
    cell_stack: Vec<RawTableCell>,
    in_tbl_pr: bool,
    in_tbl_borders: bool,
    in_tc_pr: bool,
    in_tc_borders: bool,
    in_tr_pr: bool,

    // Active paragraph / run / hyperlink / drawing state.
    para: Option<ParagraphState>,
    in_ppr: bool,
    in_num_pr: bool,
    link: Option<Link>,
    run: Option<TextRun>,
    in_rpr: bool,
    in_text: bool,
    drawing: Option<DrawingState>,
}

impl StoryParser {
    fn new() -> Self {
        Self {
            completed_sections: Vec::new(),
            blocks: Vec::new(),
            page_setup: None,
            header_rel_id: None,
            footer_rel_id: None,
            in_sect_pr: false,
            pending_section_end: false,
            table_stack: Vec::new(),
            row_is_header: Vec::new(),
            cell_stack: Vec::new(),
            in_tbl_pr: false,
            in_tbl_borders: false,
            in_tc_pr: false,
            in_tc_borders: false,
            in_tr_pr: false,
            para: None,
            in_ppr: false,
            in_num_pr: false,
            link: None,
            run: None,
            in_rpr: false,
            in_text: false,
            drawing: None,
        }
    }

    fn current_blocks_mut(&mut self) -> &mut Vec<Block> {
        if let Some(cell) = self.cell_stack.last_mut() {
            &mut cell.cell.blocks
        } else {
            &mut self.blocks
        }
    }

    fn push_completed_paragraph(&mut self, state: ParagraphState, numbering: &NumberingMap) {
        let page_break_after = state.has_page_break_after;
        let target_blocks = self.current_blocks_mut();

        if let Some(num_id) = state.list_num_id {
            let kind = numbering.kind_for(&num_id);
            let item = ListItem {
                level: state.list_level,
                blocks: vec![Block::Paragraph(state.paragraph)],
            };
            if let Some(Block::List(existing)) = target_blocks.last_mut()
                && existing.kind == kind
            {
                existing.push_item(item);
            } else {
                let mut list = List::new(kind);
                list.push_item(item);
                target_blocks.push(Block::List(list));
            }
        } else if !state.paragraph.inlines.is_empty() || !page_break_after {
            target_blocks.push(Block::Paragraph(state.paragraph));
        }

        if page_break_after {
            target_blocks.push(Block::PageBreak);
        }
    }
}

#[allow(clippy::too_many_lines)]
fn parse_story_xml<R: Read + Seek>(
    bytes: &[u8],
    part: &str,
    rels: &Relationships,
    ctx: &mut DocxContext<'_, R>,
    read_sect_pr: bool,
) -> Result<ParsedStory, OoxmlError> {
    let max_depth = ctx.pkg.limits().max_xml_depth;
    let mut reader = Reader::from_reader(bytes);
    let mut buf = Vec::new();
    let mut depth = 0usize;
    let mut state = StoryParser::new();

    loop {
        buf.clear();
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                push_depth(&mut depth, max_depth, part)?;
                handle_start(&e, part, rels, ctx, &mut state, read_sect_pr, false)?;
            }
            Ok(Event::Empty(e)) => {
                handle_start(&e, part, rels, ctx, &mut state, read_sect_pr, true)?;
            }
            Ok(Event::Text(e)) => {
                if state.in_text
                    && let Some(run) = state.run.as_mut()
                {
                    let decoded = e.unescape().map_err(|source| OoxmlError::Xml {
                        part: part.to_owned(),
                        source,
                    })?;
                    run.text.push_str(&decoded);
                }
            }
            Ok(Event::End(e)) => {
                depth = depth.saturating_sub(1);
                handle_end(local_name(e.name().as_ref()), part, rels, ctx, &mut state)?;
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

    state.completed_sections.push(ParsedSection {
        blocks: state.blocks,
        page_setup: state.page_setup,
        header_rel_id: state.header_rel_id,
        footer_rel_id: state.footer_rel_id,
    });

    Ok(ParsedStory {
        sections: state.completed_sections,
    })
}

#[allow(clippy::too_many_lines)]
fn handle_start<R: Read + Seek>(
    e: &BytesStart<'_>,
    part: &str,
    rels: &Relationships,
    ctx: &mut DocxContext<'_, R>,
    state: &mut StoryParser,
    read_sect_pr: bool,
    is_empty: bool,
) -> Result<(), OoxmlError> {
    let qname = e.name();
    let name = local_name(qname.as_ref());

    // Handle drawing internals when inside <w:drawing>.
    if let Some(drawing) = state.drawing.as_mut() {
        match name {
            b"extent" => {
                if let Some(cx) = attr_value(e, b"cx", part)?
                    && let Ok(emus) = cx.parse::<i64>()
                    && emus > 0
                {
                    drawing.width = Some(Pt::from_emus(emus));
                }
                if let Some(cy) = attr_value(e, b"cy", part)?
                    && let Ok(emus) = cy.parse::<i64>()
                    && emus > 0
                {
                    drawing.height = Some(Pt::from_emus(emus));
                }
            }
            b"docPr" => {
                if let Some(descr) = attr_value(e, b"descr", part)?
                    && !descr.is_empty()
                {
                    drawing.alt_text = Some(descr);
                }
            }
            b"blip" => {
                if let Some(rid) = attr_value(e, b"embed", part)? {
                    drawing.embed_rel_id = Some(rid);
                }
            }
            _ => {}
        }
        return Ok(());
    }

    // Section properties (<w:sectPr>).
    if state.in_sect_pr && read_sect_pr {
        let ps = state.page_setup.get_or_insert_with(PageSetup::a4);
        match name {
            b"pgSz" => {
                if let Some(w) = attr_value(e, b"w", part)?
                    && let Ok(twips) = w.parse::<i32>()
                    && twips > 0
                {
                    ps.width = Pt::from_twips(twips);
                }
                if let Some(h) = attr_value(e, b"h", part)?
                    && let Ok(twips) = h.parse::<i32>()
                    && twips > 0
                {
                    ps.height = Pt::from_twips(twips);
                }
                if let Some(orient) = attr_value(e, b"orient", part)? {
                    ps.orientation = if orient.eq_ignore_ascii_case("landscape") {
                        Orientation::Landscape
                    } else {
                        Orientation::Portrait
                    };
                }
            }
            b"pgMar" => {
                let mut m = Margins::standard();
                if let Some(v) = attr_value(e, b"top", part)?
                    && let Ok(twips) = v.parse::<i32>()
                {
                    m.top = Pt::from_twips(twips.max(0));
                }
                if let Some(v) = attr_value(e, b"right", part)?
                    && let Ok(twips) = v.parse::<i32>()
                {
                    m.right = Pt::from_twips(twips.max(0));
                }
                if let Some(v) = attr_value(e, b"bottom", part)?
                    && let Ok(twips) = v.parse::<i32>()
                {
                    m.bottom = Pt::from_twips(twips.max(0));
                }
                if let Some(v) = attr_value(e, b"left", part)?
                    && let Ok(twips) = v.parse::<i32>()
                {
                    m.left = Pt::from_twips(twips.max(0));
                }
                ps.margins = m;
            }
            b"headerReference" => {
                let hdr_type = attr_value(e, b"type", part)?;
                if (hdr_type.is_none() || hdr_type.as_deref() == Some("default"))
                    && let Some(rid) = attr_value(e, b"id", part)?
                {
                    state.header_rel_id = Some(rid);
                }
            }
            b"footerReference" => {
                let ftr_type = attr_value(e, b"type", part)?;
                if (ftr_type.is_none() || ftr_type.as_deref() == Some("default"))
                    && let Some(rid) = attr_value(e, b"id", part)?
                {
                    state.footer_rel_id = Some(rid);
                }
            }
            _ => {}
        }
        return Ok(());
    }

    match name {
        b"sectPr" if !is_empty => state.in_sect_pr = true,
        b"tbl" if !is_empty => state.table_stack.push(TableBuilder::new()),
        b"tblPr" if !is_empty => state.in_tbl_pr = true,
        b"tblBorders" if state.in_tbl_pr && !is_empty => state.in_tbl_borders = true,
        b"top" | b"right" | b"bottom" | b"left" if state.in_tbl_borders => {
            if let Some(tbl) = state.table_stack.last_mut()
                && let Some(border) = parse_ooxml_border(e, part)?
            {
                apply_border_side(&mut tbl.borders, name, border);
            }
        }
        b"gridCol" => {
            if let Some(tbl) = state.table_stack.last_mut()
                && let Some(w) = attr_value(e, b"w", part)?
                && let Ok(twips) = w.parse::<i32>()
                && twips > 0
            {
                tbl.column_widths.push(Pt::from_twips(twips));
            }
        }
        b"tr" if !is_empty => {
            if let Some(tbl) = state.table_stack.last_mut() {
                tbl.rows.push(RawTableRow {
                    is_header: false,
                    cells: Vec::new(),
                });
                state.row_is_header.push(false);
            }
        }
        b"trPr" if !is_empty => state.in_tr_pr = true,
        b"tblHeader" if state.in_tr_pr => {
            if let Some(flag) = state.row_is_header.last_mut() {
                *flag = true;
            }
        }
        b"tc" if !is_empty => {
            state.cell_stack.push(RawTableCell {
                cell: TableCell::new(),
                v_merge: VMergeState::None,
            });
        }
        b"tcPr" if !is_empty => state.in_tc_pr = true,
        b"tcBorders" if state.in_tc_pr && !is_empty => {
            state.in_tc_borders = true;
            if let Some(cell) = state.cell_stack.last_mut()
                && cell.cell.borders.is_none()
            {
                cell.cell.borders = Some(Borders::none());
            }
        }
        b"top" | b"right" | b"bottom" | b"left" if state.in_tc_borders => {
            if let Some(cell) = state.cell_stack.last_mut()
                && let Some(border) = parse_ooxml_border(e, part)?
            {
                let borders = cell.cell.borders.get_or_insert_with(Borders::none);
                apply_border_side(borders, name, border);
            }
        }
        b"shd" if state.in_tc_pr => {
            if let Some(cell) = state.cell_stack.last_mut()
                && let Some(fill) = attr_value(e, b"fill", part)?
                && !fill.eq_ignore_ascii_case("auto")
                && let Some(color) = Color::from_hex(&fill)
            {
                cell.cell.background = Some(color);
            }
        }
        b"vAlign" if state.in_tc_pr => {
            if let Some(cell) = state.cell_stack.last_mut()
                && let Some(val) = attr_value(e, b"val", part)?
            {
                cell.cell.vertical_alignment = match val.as_str() {
                    "top" => Some(VerticalAlignment::Top),
                    "center" => Some(VerticalAlignment::Middle),
                    "bottom" => Some(VerticalAlignment::Bottom),
                    _ => None,
                };
            }
        }
        b"gridSpan" if state.in_tc_pr => {
            if let Some(cell) = state.cell_stack.last_mut()
                && let Some(val) = attr_value(e, b"val", part)?
                && let Ok(span) = val.parse::<u32>()
                && span >= 1
            {
                let max_span = ctx.pkg.limits().max_table_span;
                if span > max_span {
                    return Err(OoxmlError::SecurityLimitExceeded {
                        limit: "max_table_span",
                        details: format!(
                            "table cell gridSpan {span} exceeds limit {max_span} in '{part}'"
                        ),
                    });
                }
                cell.cell.col_span = span;
            }
        }
        b"vMerge" if state.in_tc_pr => {
            if let Some(cell) = state.cell_stack.last_mut() {
                let val = attr_value(e, b"val", part)?;
                cell.v_merge = if val.as_deref() == Some("restart") {
                    VMergeState::Restart
                } else {
                    VMergeState::Continue
                };
            }
        }
        b"tcW" if state.in_tc_pr => {
            if let Some(cell) = state.cell_stack.last_mut()
                && let Some(w) = attr_value(e, b"w", part)?
                && let Ok(twips) = w.parse::<i32>()
                && twips > 0
            {
                let unit = attr_value(e, b"type", part)?;
                if unit.is_none() || unit.as_deref() == Some("dxa") {
                    cell.cell.width = Some(Pt::from_twips(twips));
                }
            }
        }
        b"p" if !is_empty => {
            state.para = Some(ParagraphState::new());
        }
        b"p" if is_empty => {
            state.push_completed_paragraph(ParagraphState::new(), &ctx.numbering);
        }
        b"pPr" if state.para.is_some() && !is_empty => state.in_ppr = true,
        b"numPr" if state.in_ppr && !is_empty => state.in_num_pr = true,
        b"ilvl" if state.in_num_pr => {
            if let Some(para) = state.para.as_mut()
                && let Some(val) = attr_value(e, b"val", part)?
                && let Ok(lvl) = val.parse::<u8>()
            {
                para.list_level = lvl;
            }
        }
        b"numId" if state.in_num_pr => {
            if let Some(para) = state.para.as_mut()
                && let Some(val) = attr_value(e, b"val", part)?
                && val != "0"
            {
                para.list_num_id = Some(val);
            }
        }
        b"pStyle" if state.in_ppr => {
            if let Some(para) = state.para.as_mut()
                && let Some(val) = attr_value(e, b"val", part)?
            {
                para.paragraph.style_id = Some(val.into());
            }
        }
        b"hyperlink" if state.para.is_some() && !is_empty => {
            let target = attr_value(e, b"id", part)?
                .and_then(|rid| rels.get(&rid).map(|r| r.target.clone()))
                .unwrap_or_default();
            let tooltip = attr_value(e, b"tooltip", part)?;
            state.link = Some(Link {
                target,
                tooltip,
                runs: Vec::new(),
            });
        }
        b"r" if state.para.is_some() && !is_empty => {
            state.run = Some(TextRun::new(""));
        }
        b"rPr" if state.run.is_some() && !is_empty => state.in_rpr = true,
        b"rStyle" if state.in_rpr => {
            if let Some(run) = state.run.as_mut()
                && let Some(val) = attr_value(e, b"val", part)?
            {
                run.style_id = Some(val.into());
            }
        }
        b"t" if state.run.is_some() && !is_empty => state.in_text = true,
        b"tab" if state.run.is_some() => {
            if let Some(run) = state.run.as_mut() {
                run.text.push('\t');
            }
        }
        b"br" if state.para.is_some() => {
            let br_type = attr_value(e, b"type", part)?;
            if br_type.as_deref() == Some("page") {
                if let Some(para) = state.para.as_mut() {
                    para.has_page_break_after = true;
                }
            } else {
                flush_active_run(state);
                if let Some(para) = state.para.as_mut() {
                    para.paragraph.inlines.push(Inline::LineBreak(LineBreak));
                }
            }
        }
        b"drawing" if state.para.is_some() && !is_empty => {
            flush_active_run(state);
            state.drawing = Some(DrawingState::new());
        }
        b"oMath" | b"oMathPara" | b"pict" => {
            ctx.diagnostics.push(
                Diagnostic::warning(
                    DiagnosticCode::UnsupportedOoxmlElement,
                    format!(
                        "unsupported OOXML element <{}> skipped",
                        String::from_utf8_lossy(name)
                    ),
                )
                .with_location(part),
            );
        }
        _ => {
            if state.in_rpr {
                if let Some(run) = state.run.as_mut() {
                    apply_rpr_element(e, part, &mut run.style)?;
                }
            } else if state.in_ppr
                && !state.in_num_pr
                && let Some(para) = state.para.as_mut()
            {
                apply_ppr_element(e, part, &mut para.paragraph.style)?;
            }
        }
    }

    Ok(())
}

fn flush_active_run(state: &mut StoryParser) {
    if let Some(run) = state.run.as_mut()
        && !run.text.is_empty()
    {
        let finished = TextRun {
            text: std::mem::take(&mut run.text),
            style_id: run.style_id.clone(),
            style: run.style.clone(),
        };
        if let Some(link) = state.link.as_mut() {
            link.runs.push(finished);
        } else if let Some(para) = state.para.as_mut() {
            para.paragraph.inlines.push(Inline::TextRun(finished));
        }
    }
}

#[allow(clippy::too_many_lines)]
fn handle_end<R: Read + Seek>(
    name: &[u8],
    part: &str,
    rels: &Relationships,
    ctx: &mut DocxContext<'_, R>,
    state: &mut StoryParser,
) -> Result<(), OoxmlError> {
    match name {
        b"drawing" => {
            if let Some(drawing) = state.drawing.take() {
                if let Some(rel_id) = drawing.embed_rel_id {
                    if let Some(resource_id) = ctx.load_image(part, rels, &rel_id)?
                        && let Some(para) = state.para.as_mut()
                    {
                        para.paragraph.inlines.push(Inline::Image(InlineImage {
                            resource_id,
                            width: drawing.width,
                            height: drawing.height,
                            alt_text: drawing.alt_text,
                        }));
                    }
                } else {
                    ctx.diagnostics.push(
                        Diagnostic::warning(
                            DiagnosticCode::UnsupportedOoxmlElement,
                            "drawing without embedded raster image (e.g. shape or SmartArt) skipped",
                        )
                        .with_location(part),
                    );
                }
            }
        }
        b"sectPr" => {
            state.in_sect_pr = false;
            if state.in_ppr {
                state.pending_section_end = true;
            }
        }
        b"t" => state.in_text = false,
        b"rPr" => state.in_rpr = false,
        b"r" => {
            if let Some(run) = state.run.take()
                && !run.text.is_empty()
            {
                if let Some(link) = state.link.as_mut() {
                    link.runs.push(run);
                } else if let Some(para) = state.para.as_mut() {
                    para.paragraph.inlines.push(Inline::TextRun(run));
                }
            }
            state.in_rpr = false;
            state.in_text = false;
        }
        b"hyperlink" => {
            if let Some(link) = state.link.take()
                && let Some(para) = state.para.as_mut()
            {
                para.paragraph.inlines.push(Inline::Link(link));
            }
        }
        b"numPr" => state.in_num_pr = false,
        b"pPr" => {
            state.in_ppr = false;
            state.in_num_pr = false;
        }
        b"p" => {
            if let Some(para_state) = state.para.take() {
                let is_empty_sect_break =
                    state.pending_section_end && para_state.paragraph.inlines.is_empty();
                if !is_empty_sect_break {
                    state.push_completed_paragraph(para_state, &ctx.numbering);
                }
            }
            if state.pending_section_end {
                state.completed_sections.push(ParsedSection {
                    blocks: std::mem::take(&mut state.blocks),
                    page_setup: state.page_setup.take(),
                    header_rel_id: state.header_rel_id.take(),
                    footer_rel_id: state.footer_rel_id.take(),
                });
                state.pending_section_end = false;
            }
            state.in_ppr = false;
            state.in_num_pr = false;
        }
        b"tblBorders" => state.in_tbl_borders = false,
        b"tblPr" => {
            state.in_tbl_pr = false;
            state.in_tbl_borders = false;
        }
        b"tcBorders" => state.in_tc_borders = false,
        b"tcPr" => {
            state.in_tc_pr = false;
            state.in_tc_borders = false;
        }
        b"tc" => {
            if let Some(cell) = state.cell_stack.pop()
                && let Some(tbl) = state.table_stack.last_mut()
                && let Some(row) = tbl.rows.last_mut()
            {
                row.cells.push(cell);
            }
            state.in_tc_pr = false;
        }
        b"trPr" => state.in_tr_pr = false,
        b"tr" => {
            if let Some(is_header) = state.row_is_header.pop()
                && let Some(tbl) = state.table_stack.last_mut()
                && let Some(row) = tbl.rows.last_mut()
            {
                row.is_header = is_header;
            }
            state.in_tr_pr = false;
        }
        b"tbl" => {
            if let Some(builder) = state.table_stack.pop() {
                let header_flags: Vec<bool> = builder.rows.iter().map(|r| r.is_header).collect();
                let mut table = builder.finish();
                for (row, is_hdr) in table.rows.iter_mut().zip(header_flags) {
                    row.is_header = is_hdr;
                }
                state.current_blocks_mut().push(Block::Table(table));
            }
        }
        _ => {}
    }

    Ok(())
}

fn parse_ooxml_border(e: &BytesStart<'_>, part: &str) -> Result<Option<Border>, OoxmlError> {
    if let Some(val) = attr_value(e, b"val", part)?
        && (val.eq_ignore_ascii_case("none") || val.eq_ignore_ascii_case("nil"))
    {
        return Ok(None);
    }
    let width = if let Some(sz) = attr_value(e, b"sz", part)?
        && let Ok(eighths) = sz.parse::<u32>()
    {
        #[allow(clippy::cast_precision_loss)]
        Pt::new(eighths as f32 / 8.0)
    } else {
        Pt::new(0.5)
    };
    let color = attr_value(e, b"color", part)?
        .filter(|c| !c.eq_ignore_ascii_case("auto"))
        .and_then(|c| Color::from_hex(&c))
        .unwrap_or(Color::BLACK);
    Ok(Some(Border::new(width, color)))
}

const fn apply_border_side(borders: &mut Borders, side: &[u8], border: Border) {
    match side {
        b"top" => borders.top = Some(border),
        b"right" => borders.right = Some(border),
        b"bottom" => borders.bottom = Some(border),
        b"left" => borders.left = Some(border),
        _ => {}
    }
}

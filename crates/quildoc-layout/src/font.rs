//! Configurable font registry, OpenType shaping (`rustybuzz`), and glyph width measurement
//! (`ttf-parser` + Standard 14 fallback + optional `bundled-fonts`).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use quildoc_ir::{Diagnostic, DiagnosticCode, Diagnostics, Pt};
use ttf_parser::Face;

use crate::error::LayoutError;

/// A single shaped glyph produced by [`FontRegistry::shape_text`] via `rustybuzz`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShapedGlyph {
    /// Glyph identifier within the font face.
    pub glyph_id: u16,
    /// Horizontal advance width in typographic points (includes kerning/ligatures).
    pub x_advance: Pt,
    /// Horizontal placement offset in typographic points.
    pub x_offset: Pt,
    /// Vertical placement offset in typographic points.
    pub y_offset: Pt,
    /// Byte index in the source UTF-8 string (cluster mapping).
    pub cluster: u32,
}

#[cfg(feature = "bundled-fonts")]
static BUNDLED_LATO_REGULAR: &[u8] = include_bytes!("../assets/fonts/Lato-Regular.ttf");

#[cfg(feature = "bundled-fonts")]
static BUNDLED_LATO_BOLD: &[u8] = include_bytes!("../assets/fonts/Lato-Bold.ttf");

/// Built-in PDF Standard 14 fallback fonts (used when no custom TTF is loaded).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StandardFont {
    /// Helvetica Regular.
    Helvetica,
    /// Helvetica Bold.
    HelveticaBold,
    /// Helvetica Oblique (Italic).
    HelveticaOblique,
    /// Helvetica Bold Oblique.
    HelveticaBoldOblique,
}

impl StandardFont {
    /// Selects the Standard 14 Helvetica variant matching `(bold, italic)`.
    pub const fn from_style(bold: bool, italic: bool) -> Self {
        match (bold, italic) {
            (false, false) => Self::Helvetica,
            (true, false) => Self::HelveticaBold,
            (false, true) => Self::HelveticaOblique,
            (true, true) => Self::HelveticaBoldOblique,
        }
    }

    /// Returns the PDF `BaseFont` name (e.g. `"Helvetica-Bold"`).
    pub const fn pdf_name(self) -> &'static str {
        match self {
            Self::Helvetica => "Helvetica",
            Self::HelveticaBold => "Helvetica-Bold",
            Self::HelveticaOblique => "Helvetica-Oblique",
            Self::HelveticaBoldOblique => "Helvetica-BoldOblique",
        }
    }
}

/// Identifier of a resolved font face inside [`FontRegistry`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FontId {
    /// Built-in Standard 14 fallback font.
    Standard(StandardFont),
    /// User-registered TrueType/OpenType font stored in [`FontRegistry`].
    Loaded(usize),
}

/// A validated TrueType/OpenType font stored in [`FontRegistry`].
#[derive(Debug, Clone)]
pub struct LoadedFont {
    /// Family/identifier registered by the caller.
    pub name: String,
    /// Raw immutable font bytes (`Arc<[u8]>` for zero-copy sharing with `quildoc-pdf`).
    pub bytes: Arc<[u8]>,
    /// Units per EM from the `head` table.
    pub units_per_em: u16,
    /// Typographic ascender in font units.
    pub ascender: i16,
    /// Typographic descender in font units (typically negative).
    pub descender: i16,
    /// Whether the font face reports bold weight.
    pub is_bold: bool,
    /// Whether the font face reports italic/oblique slant.
    pub is_italic: bool,
}

/// Line vertical metrics in typographic points for a given font size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontMetrics {
    /// Distance from top of line box to baseline.
    pub ascent: Pt,
    /// Distance from baseline to bottom of line box (positive magnitude).
    pub descent: Pt,
}

/// Registry of fonts used by [`crate::LayoutEngine`] and `quildoc-pdf`.
///
/// Works out-of-the-box with zero configuration (`FontRegistry::new()`) using
/// built-in Helvetica Standard 14 metrics, and supports loading real TrueType /
/// OpenType fonts from bytes or files for full Unicode rendering and embedding.
#[derive(Debug, Clone, Default)]
pub struct FontRegistry {
    loaded: Vec<LoadedFont>,
    by_key: BTreeMap<(String, bool, bool), usize>,
    by_name: BTreeMap<String, usize>,
    default_family: Option<String>,
}

impl FontRegistry {
    /// Creates an empty [`FontRegistry`] with built-in Standard 14 Helvetica fallback.
    pub const fn new() -> Self {
        Self {
            loaded: Vec::new(),
            by_key: BTreeMap::new(),
            by_name: BTreeMap::new(),
            default_family: None,
        }
    }

    /// Creates a [`FontRegistry`] pre-loaded with the bundled SIL OFL 1.1 `Lato`
    /// Regular and Bold TrueType fonts, configured as the default font family.
    ///
    /// Guarantees full Unicode rendering in PDFs across Linux, Docker, and WASM
    /// without distributing external `.ttf` files.
    #[cfg(feature = "bundled-fonts")]
    pub fn with_bundled_fonts() -> Self {
        let mut reg = Self::new();
        let _ = reg.load_bytes("Lato", BUNDLED_LATO_REGULAR);
        let _ = reg.load_bytes("Lato", BUNDLED_LATO_BOLD);
        reg.set_default("Lato");
        reg
    }

    /// Loads and validates a TrueType/OpenType font from bytes under `name`.
    ///
    /// # Errors
    ///
    /// Returns [`LayoutError::InvalidFont`] if `bytes` cannot be parsed as a
    /// valid TrueType/OpenType face or declares `units_per_em == 0`.
    pub fn load_bytes(
        &mut self,
        name: impl Into<String>,
        bytes: impl Into<Arc<[u8]>>,
    ) -> Result<FontId, LayoutError> {
        let name = name.into();
        let bytes: Arc<[u8]> = bytes.into();
        let face = Face::parse(&bytes, 0).map_err(|err| LayoutError::InvalidFont {
            name: name.clone(),
            reason: format!("{err}"),
        })?;

        let units_per_em = face.units_per_em();
        if units_per_em == 0 {
            return Err(LayoutError::InvalidFont {
                name,
                reason: "font declares units_per_em = 0".to_owned(),
            });
        }

        let is_bold = face.is_bold();
        let is_italic = face.is_italic() || face.is_oblique();
        let ascender = face.ascender();
        let descender = face.descender();
        let idx = self.loaded.len();
        let key_name = name.to_ascii_lowercase();

        self.loaded.push(LoadedFont {
            name,
            bytes,
            units_per_em,
            ascender,
            descender,
            is_bold,
            is_italic,
        });
        self.by_key
            .insert((key_name.clone(), is_bold, is_italic), idx);
        self.by_name.entry(key_name).or_insert(idx);

        Ok(FontId::Loaded(idx))
    }

    /// Loads a TrueType/OpenType font directly from a filesystem path.
    ///
    /// # Errors
    ///
    /// Returns [`LayoutError::Io`] if the file cannot be read from disk, or
    /// [`LayoutError::InvalidFont`] if the file is not a valid TrueType/OpenType font.
    pub fn load_file(
        &mut self,
        name: impl Into<String>,
        path: impl AsRef<Path>,
    ) -> Result<FontId, LayoutError> {
        let bytes = std::fs::read(path)?;
        self.load_bytes(name, bytes)
    }

    /// Sets the default font family used when a document requests `"sans-serif"`
    /// or when falling back from an unregistered family.
    pub fn set_default(&mut self, family: impl Into<String>) {
        self.default_family = Some(family.into());
    }

    /// Returns a loaded font by its index (`FontId::Loaded(idx)`).
    pub fn get_loaded(&self, index: usize) -> Option<&LoadedFont> {
        self.loaded.get(index)
    }

    /// Returns all loaded TrueType/OpenType fonts.
    pub fn loaded_fonts(&self) -> &[LoadedFont] {
        &self.loaded
    }

    /// Resolves a `(family, bold, italic)` request to a [`FontId`], recording
    /// non-fatal diagnostics when a custom family is missing and substituted.
    pub fn resolve(
        &self,
        family: &str,
        bold: bool,
        italic: bool,
        diagnostics: &mut Diagnostics,
    ) -> FontId {
        let lower = family.to_ascii_lowercase();

        // 1. Exact (family, bold, italic) match in loaded fonts.
        if let Some(&idx) = self.by_key.get(&(lower.clone(), bold, italic)) {
            return FontId::Loaded(idx);
        }
        // 2. Family match (regular variant) in loaded fonts.
        if let Some(&idx) = self.by_name.get(&lower) {
            return FontId::Loaded(idx);
        }

        // 3. Configured default family in loaded fonts.
        if let Some(def) = &self.default_family {
            let def_lower = def.to_ascii_lowercase();
            if let Some(&idx) = self
                .by_key
                .get(&(def_lower.clone(), bold, italic))
                .or_else(|| self.by_name.get(&def_lower))
            {
                if lower != "sans-serif" && lower != "helvetica" && lower != def_lower {
                    diagnostics.push(Diagnostic::warning(
                        DiagnosticCode::FontSubstituted,
                        format!("font '{family}' not found; substituted with default '{def}'"),
                    ));
                }
                return FontId::Loaded(idx);
            }
        }

        // 4. Built-in Standard 14 Helvetica fallback.
        let std_font = StandardFont::from_style(bold, italic);
        if lower != "sans-serif" && lower != "helvetica" && lower != "arial" {
            diagnostics.push(Diagnostic::warning(
                DiagnosticCode::MissingFont,
                format!(
                    "font '{family}' not registered; falling back to {}",
                    std_font.pdf_name()
                ),
            ));
        }
        FontId::Standard(std_font)
    }

    /// Computes vertical ascent/descent metrics in points for `font_id` at `font_size`.
    pub fn metrics(&self, font_id: FontId, font_size: Pt) -> FontMetrics {
        match font_id {
            FontId::Standard(_) => FontMetrics {
                ascent: Pt::new(font_size.get() * 0.78),
                descent: Pt::new(font_size.get() * 0.22),
            },
            FontId::Loaded(idx) => {
                if let Some(font) = self.loaded.get(idx) {
                    let scale = font_size.get() / f32::from(font.units_per_em);
                    FontMetrics {
                        ascent: Pt::new(f32::from(font.ascender).max(0.0) * scale),
                        descent: Pt::new(f32::from(font.descender).abs() * scale),
                    }
                } else {
                    FontMetrics {
                        ascent: Pt::new(font_size.get() * 0.78),
                        descent: Pt::new(font_size.get() * 0.22),
                    }
                }
            }
        }
    }

    /// Shapes `text` using `rustybuzz` (kerning, ligatures, complex scripts, and `BiDi`
    /// direction detection) when `font_id` refers to a loaded TrueType/OpenType font.
    ///
    /// Returns `None` for Standard 14 fallback fonts.
    pub fn shape_text(
        &self,
        font_id: FontId,
        font_size: Pt,
        text: &str,
    ) -> Option<Vec<ShapedGlyph>> {
        let FontId::Loaded(idx) = font_id else {
            return None;
        };
        let font = self.loaded.get(idx)?;
        let face = rustybuzz::Face::from_slice(&font.bytes, 0)?;
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(text);
        buffer.guess_segment_properties();

        let output = rustybuzz::shape(&face, &[], buffer);
        let scale = font_size.get() / f32::from(font.units_per_em.max(1));
        let infos = output.glyph_infos();
        let positions = output.glyph_positions();

        let mut glyphs = Vec::with_capacity(infos.len());
        for (info, pos) in infos.iter().zip(positions.iter()) {
            #[allow(clippy::cast_precision_loss)]
            glyphs.push(ShapedGlyph {
                glyph_id: u16::try_from(info.glyph_id).unwrap_or(0),
                x_advance: Pt::new(pos.x_advance as f32 * scale),
                x_offset: Pt::new(pos.x_offset as f32 * scale),
                y_offset: Pt::new(pos.y_offset as f32 * scale),
                cluster: info.cluster,
            });
        }
        Some(glyphs)
    }

    /// Measures the horizontal advance width of `text` in typographic points,
    /// using `rustybuzz` shaping (kerning & ligatures) for loaded TrueType/OpenType fonts.
    pub fn measure_text(&self, font_id: FontId, font_size: Pt, text: &str) -> Pt {
        match font_id {
            FontId::Standard(std_font) => measure_standard_helvetica(std_font, font_size, text),
            FontId::Loaded(_) => {
                if let Some(glyphs) = self.shape_text(font_id, font_size, text) {
                    let total: f32 = glyphs.iter().map(|g| g.x_advance.get()).sum();
                    return Pt::new(total);
                }
                measure_standard_helvetica(StandardFont::Helvetica, font_size, text)
            }
        }
    }
}

/// Deterministic approximate width table (in 1/1000 EM) for Standard 14 Helvetica.
fn measure_standard_helvetica(font: StandardFont, font_size: Pt, text: &str) -> Pt {
    let bold_factor = match font {
        StandardFont::HelveticaBold | StandardFont::HelveticaBoldOblique => 1.05,
        StandardFont::Helvetica | StandardFont::HelveticaOblique => 1.0,
    };
    let mut units = 0.0f32;
    for ch in text.chars() {
        let w = match ch {
            ' ' | 'i' | 'l' | '!' | '|' | '.' | ',' | ':' | ';' | '\'' => 278.0,
            'I' | 'j' | 't' | 'f' | 'r' | '(' | ')' | '[' | ']' | '-' | '/' => 333.0,
            'm' | 'w' => 833.0,
            'M' | 'W' => 889.0,
            'A'..='Z' | 'Á' | 'À' | 'Ã' | 'Â' | 'É' | 'Ê' | 'Í' | 'Ó' | 'Õ' | 'Ô' | 'Ú' | 'Ç' => {
                667.0
            }
            '\t' => 1112.0,
            _ => 556.0,
        };
        units += w;
    }
    Pt::new((units / 1000.0) * font_size.get() * bold_factor)
}

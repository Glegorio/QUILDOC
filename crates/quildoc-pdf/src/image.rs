//! Safe PNG decoding (with alpha `SMask` support) and JPEG header inspection for PDF `XObjects`.

use std::io::{Cursor, Write};

use flate2::Compression;
use flate2::write::ZlibEncoder;
use quildoc_ir::{ImageFormat, ImageResource};

use crate::error::PdfError;

/// Maximum image width or height accepted before decoding, guarding against OOM (RNF-003).
pub const MAX_IMAGE_DIMENSION: u32 = 16_384;

/// Maximum total pixel count (`width * height`) accepted before decoding (SEC-002).
pub const MAX_IMAGE_PIXELS: u64 = 25_000_000;

/// Maximum decoded pixel buffer size in bytes (`64 MiB`) accepted before allocation (SEC-002).
pub const MAX_DECODED_IMAGE_BYTES: usize = 64 * 1024 * 1024;

/// Supported JPEG color spaces for direct PDF `DCTDecode` embedding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum JpegColorSpace {
    Gray,
    Rgb,
    Cmyk,
}

/// Decoded image payload ready for emission as a PDF Image `XObject`.
pub(crate) enum PdfImageData {
    /// Raw JPEG stream emitted directly with `/Filter /DCTDecode`.
    Jpeg {
        width: u32,
        height: u32,
        color_space: JpegColorSpace,
        bytes: Vec<u8>,
    },
    /// Flate-compressed RGB pixels plus optional Flate-compressed 8-bit alpha `SMask`.
    FlateRgb {
        width: u32,
        height: u32,
        rgb_deflated: Vec<u8>,
        alpha_deflated: Option<Vec<u8>>,
    },
}

/// Prepares an [`ImageResource`] for PDF embedding (JPEG, PNG, or WebP).
///
/// SVG resources are rendered directly as vector primitives by `crate::svg`.
pub(crate) fn prepare_pdf_image(resource: &ImageResource) -> Result<PdfImageData, PdfError> {
    match resource.format {
        ImageFormat::Jpeg => prepare_jpeg(&resource.bytes),
        ImageFormat::Png => prepare_png(&resource.bytes),
        ImageFormat::WebP => prepare_webp(&resource.bytes),
        ImageFormat::Svg => Err(PdfError::InvalidImage {
            reason: "SVG images are rendered as vector paths, not raster XObjects".to_owned(),
        }),
    }
}

fn prepare_webp(bytes: &[u8]) -> Result<PdfImageData, PdfError> {
    let mut decoder =
        image_webp::WebPDecoder::new(Cursor::new(bytes)).map_err(|err| PdfError::InvalidImage {
            reason: format!("WebP header error: {err}"),
        })?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 || width > MAX_IMAGE_DIMENSION || height > MAX_IMAGE_DIMENSION {
        return Err(PdfError::InvalidImage {
            reason: format!("WebP dimensions {width}×{height} out of allowed bounds"),
        });
    }
    if u64::from(width).saturating_mul(u64::from(height)) > MAX_IMAGE_PIXELS {
        return Err(PdfError::InvalidImage {
            reason: format!(
                "WebP pixel count ({width}×{height}) exceeds limit of {MAX_IMAGE_PIXELS} pixels"
            ),
        });
    }
    let output_buf_size = decoder.output_buffer_size().unwrap_or(usize::MAX);
    if output_buf_size > MAX_DECODED_IMAGE_BYTES {
        return Err(PdfError::InvalidImage {
            reason: format!(
                "WebP decoded buffer ({output_buf_size} bytes) exceeds limit of {MAX_DECODED_IMAGE_BYTES} bytes"
            ),
        });
    }
    let has_alpha = decoder.has_alpha();
    let mut raw = vec![0u8; output_buf_size];
    decoder
        .read_image(&mut raw)
        .map_err(|err| PdfError::InvalidImage {
            reason: format!("WebP decode error: {err}"),
        })?;

    let (rgb, alpha) = if has_alpha {
        let mut rgb = Vec::with_capacity((raw.len() / 4) * 3);
        let mut a = Vec::with_capacity(raw.len() / 4);
        for chunk in raw.chunks_exact(4) {
            rgb.extend_from_slice(&chunk[0..3]);
            a.push(chunk[3]);
        }
        let any_transparent = a.iter().any(|&v| v < 255);
        (rgb, if any_transparent { Some(a) } else { None })
    } else {
        (raw, None)
    };

    let rgb_deflated = zlib_compress(&rgb)?;
    let alpha_deflated = match alpha {
        Some(a) => Some(zlib_compress(&a)?),
        None => None,
    };

    Ok(PdfImageData::FlateRgb {
        width,
        height,
        rgb_deflated,
        alpha_deflated,
    })
}

fn prepare_jpeg(bytes: &[u8]) -> Result<PdfImageData, PdfError> {
    let (width, height, components) =
        parse_jpeg_sof(bytes).ok_or_else(|| PdfError::InvalidImage {
            reason: "could not locate valid JPEG SOF header".to_owned(),
        })?;
    if width == 0 || height == 0 || width > MAX_IMAGE_DIMENSION || height > MAX_IMAGE_DIMENSION {
        return Err(PdfError::InvalidImage {
            reason: format!("JPEG dimensions {width}×{height} out of allowed bounds"),
        });
    }
    if u64::from(width).saturating_mul(u64::from(height)) > MAX_IMAGE_PIXELS {
        return Err(PdfError::InvalidImage {
            reason: format!(
                "JPEG pixel count ({width}×{height}) exceeds limit of {MAX_IMAGE_PIXELS} pixels"
            ),
        });
    }
    let color_space = match components {
        1 => JpegColorSpace::Gray,
        3 => JpegColorSpace::Rgb,
        4 => JpegColorSpace::Cmyk,
        other => {
            return Err(PdfError::InvalidImage {
                reason: format!("unsupported JPEG component count: {other}"),
            });
        }
    };
    Ok(PdfImageData::Jpeg {
        width,
        height,
        color_space,
        bytes: bytes.to_vec(),
    })
}

/// Scans JPEG markers for SOF0 (`0xC0`) or SOF2 (`0xC2`) to read `(width, height, components)`.
fn parse_jpeg_sof(bytes: &[u8]) -> Option<(u32, u32, u8)> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return None;
    }
    let mut i = 2usize;
    while i + 1 < bytes.len() {
        if bytes[i] != 0xFF {
            i += 1;
            continue;
        }
        while i < bytes.len() && bytes[i] == 0xFF {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let marker = bytes[i];
        i += 1;
        // Standalone markers without length field.
        if marker == 0xD9 || marker == 0xDA {
            break;
        }
        if (0xD0..=0xD7).contains(&marker) || marker == 0x01 {
            continue;
        }
        if i + 1 >= bytes.len() {
            break;
        }
        let seg_len = usize::from(u16::from_be_bytes([bytes[i], bytes[i + 1]]));
        if seg_len < 2 || i + seg_len > bytes.len() {
            break;
        }
        if matches!(marker, 0xC0..=0xC2) && seg_len >= 8 {
            let height = u32::from(u16::from_be_bytes([bytes[i + 3], bytes[i + 4]]));
            let width = u32::from(u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]));
            let components = bytes[i + 7];
            return Some((width, height, components));
        }
        i += seg_len;
    }
    None
}

fn prepare_png(bytes: &[u8]) -> Result<PdfImageData, PdfError> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|err| PdfError::InvalidImage {
        reason: format!("PNG header error: {err}"),
    })?;

    let info = reader.info();
    if info.width == 0
        || info.height == 0
        || info.width > MAX_IMAGE_DIMENSION
        || info.height > MAX_IMAGE_DIMENSION
    {
        return Err(PdfError::InvalidImage {
            reason: format!(
                "PNG dimensions {}×{} out of allowed bounds",
                info.width, info.height
            ),
        });
    }
    if u64::from(info.width).saturating_mul(u64::from(info.height)) > MAX_IMAGE_PIXELS {
        return Err(PdfError::InvalidImage {
            reason: format!(
                "PNG pixel count ({}×{}) exceeds limit of {MAX_IMAGE_PIXELS} pixels",
                info.width, info.height
            ),
        });
    }

    let output_buf_size = reader.output_buffer_size();
    if output_buf_size > MAX_DECODED_IMAGE_BYTES {
        return Err(PdfError::InvalidImage {
            reason: format!(
                "PNG decoded buffer ({output_buf_size} bytes) exceeds limit of {MAX_DECODED_IMAGE_BYTES} bytes"
            ),
        });
    }

    let mut raw = vec![0u8; output_buf_size];
    let output_info = reader
        .next_frame(&mut raw)
        .map_err(|err| PdfError::InvalidImage {
            reason: format!("PNG decode error: {err}"),
        })?;
    let pixels = &raw[..output_info.buffer_size()];

    let (rgb, alpha) = match output_info.color_type {
        png::ColorType::Rgb => (pixels.to_vec(), None),
        png::ColorType::Rgba => {
            let mut rgb = Vec::with_capacity((pixels.len() / 4) * 3);
            let mut a = Vec::with_capacity(pixels.len() / 4);
            for chunk in pixels.chunks_exact(4) {
                rgb.extend_from_slice(&chunk[0..3]);
                a.push(chunk[3]);
            }
            let has_transparency = a.iter().any(|&v| v < 255);
            (rgb, if has_transparency { Some(a) } else { None })
        }
        png::ColorType::Grayscale => {
            let mut rgb = Vec::with_capacity(pixels.len() * 3);
            for &g in pixels {
                rgb.extend_from_slice(&[g, g, g]);
            }
            (rgb, None)
        }
        png::ColorType::GrayscaleAlpha => {
            let mut rgb = Vec::with_capacity((pixels.len() / 2) * 3);
            let mut a = Vec::with_capacity(pixels.len() / 2);
            for chunk in pixels.chunks_exact(2) {
                rgb.extend_from_slice(&[chunk[0], chunk[0], chunk[0]]);
                a.push(chunk[1]);
            }
            let has_transparency = a.iter().any(|&v| v < 255);
            (rgb, if has_transparency { Some(a) } else { None })
        }
        png::ColorType::Indexed => {
            return Err(PdfError::InvalidImage {
                reason: "unexpected unexpanded indexed PNG".to_owned(),
            });
        }
    };

    let rgb_deflated = zlib_compress(&rgb)?;
    let alpha_deflated = match alpha {
        Some(a) => Some(zlib_compress(&a)?),
        None => None,
    };

    Ok(PdfImageData::FlateRgb {
        width: output_info.width,
        height: output_info.height,
        rgb_deflated,
        alpha_deflated,
    })
}

pub(crate) fn zlib_compress(data: &[u8]) -> Result<Vec<u8>, PdfError> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data)?;
    Ok(encoder.finish()?)
}

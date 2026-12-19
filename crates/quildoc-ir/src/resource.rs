//! Document-managed binary resources (such as raster images).
//!
//! Resources are stored once in [`Resources`] and referenced by [`ResourceId`]
//! across blocks and inlines. Raw bytes are backed by `Arc<[u8]>` so cloning a
//! resource handle avoids copying large buffers (see ADR-0002).

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

/// Stable identifier for a binary resource stored in [`Resources`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ResourceId(pub u64);

impl fmt::Display for ResourceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "res:{}", self.0)
    }
}

/// Supported image formats (raster and vector).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ImageFormat {
    /// Portable Network Graphics (`.png`).
    Png,
    /// Joint Photographic Experts Group (`.jpg` / `.jpeg`).
    Jpeg,
    /// WebP raster image (`.webp`).
    WebP,
    /// Scalable Vector Graphics (`.svg`).
    Svg,
}

impl ImageFormat {
    /// Returns the canonical MIME type for this image format.
    pub const fn mime_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::WebP => "image/webp",
            Self::Svg => "image/svg+xml",
        }
    }

    /// Returns the canonical file extension (without leading dot).
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpeg",
            Self::WebP => "webp",
            Self::Svg => "svg",
        }
    }

    /// Detects the [`ImageFormat`] automatically from magic bytes, falling back to
    /// the file extension when `path` is provided.
    pub fn detect(bytes: &[u8], path: Option<&std::path::Path>) -> Option<Self> {
        if bytes.len() >= 8 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
            return Some(Self::Png);
        }
        if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
            return Some(Self::Jpeg);
        }
        if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
            return Some(Self::WebP);
        }
        if let Ok(text) = std::str::from_utf8(bytes) {
            let trimmed = text.trim_start_matches('\u{feff}').trim_start();
            if trimmed.starts_with("<svg")
                || (trimmed.starts_with("<?xml") && trimmed.contains("<svg"))
            {
                return Some(Self::Svg);
            }
        }
        if let Some(ext) = path
            .and_then(std::path::Path::extension)
            .and_then(|e| e.to_str())
        {
            match ext.to_ascii_lowercase().as_str() {
                "png" => return Some(Self::Png),
                "jpg" | "jpeg" => return Some(Self::Jpeg),
                "webp" => return Some(Self::WebP),
                "svg" => return Some(Self::Svg),
                _ => {}
            }
        }
        None
    }
}

/// A raster image resource owned by a [`crate::Document`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ImageResource {
    /// Unique identifier within the document's [`Resources`].
    pub id: ResourceId,
    /// Encoded image format.
    pub format: ImageFormat,
    /// Immutable encoded image bytes.
    pub bytes: Arc<[u8]>,
    /// Optional intrinsic width in pixels.
    pub width_px: Option<u32>,
    /// Optional intrinsic height in pixels.
    pub height_px: Option<u32>,
    /// Optional original filename or label.
    pub name: Option<String>,
}

/// Registry of binary resources owned by a [`crate::Document`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Resources {
    next_id: u64,
    images: BTreeMap<ResourceId, ImageResource>,
}

impl Resources {
    /// Creates an empty resource registry.
    pub const fn new() -> Self {
        Self {
            next_id: 1,
            images: BTreeMap::new(),
        }
    }

    /// Registers an image from owned or shared bytes and returns its assigned [`ResourceId`].
    pub fn insert_image(&mut self, format: ImageFormat, bytes: impl Into<Arc<[u8]>>) -> ResourceId {
        let id = ResourceId(self.next_id);
        self.next_id = self.next_id.saturating_add(1);
        let resource = ImageResource {
            id,
            format,
            bytes: bytes.into(),
            width_px: None,
            height_px: None,
            name: None,
        };
        self.images.insert(id, resource);
        id
    }

    /// Registers an image with optional pixel dimensions and name.
    pub fn insert_image_with_metadata(
        &mut self,
        format: ImageFormat,
        bytes: impl Into<Arc<[u8]>>,
        width_px: Option<u32>,
        height_px: Option<u32>,
        name: Option<String>,
    ) -> ResourceId {
        let id = self.insert_image(format, bytes);
        if let Some(image) = self.images.get_mut(&id) {
            image.width_px = width_px;
            image.height_px = height_px;
            image.name = name;
        }
        id
    }

    /// Looks up an image resource by [`ResourceId`].
    pub fn get_image(&self, id: ResourceId) -> Option<&ImageResource> {
        self.images.get(&id)
    }

    /// Returns `true` if an image with the given [`ResourceId`] exists.
    pub fn contains_image(&self, id: ResourceId) -> bool {
        self.images.contains_key(&id)
    }

    /// Removes an image resource by [`ResourceId`], returning it if present.
    pub fn remove_image(&mut self, id: ResourceId) -> Option<ImageResource> {
        self.images.remove(&id)
    }

    /// Returns an iterator over all registered images in deterministic ID order.
    pub fn images(&self) -> impl Iterator<Item = &ImageResource> {
        self.images.values()
    }

    /// Returns the number of registered image resources.
    pub fn len(&self) -> usize {
        self.images.len()
    }

    /// Returns `true` if no resources are registered.
    pub fn is_empty(&self) -> bool {
        self.images.is_empty()
    }
}

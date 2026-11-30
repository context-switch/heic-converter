//! Decode HEIC/HEIF files and re-encode them into common image formats.
//!
//! The CLI in `main.rs` is a thin wrapper around [`convert_file`]; a future
//! drag-and-drop UI can call the same function.

use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::Once;

use anyhow::{Context, Result, bail};
use clap::ValueEnum;
use image::codecs::{gif::GifEncoder, jpeg::JpegEncoder, webp::WebPEncoder};
use image::{DynamicImage, ImageFormat, ImageReader};

/// Output formats the converter can write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum OutputFormat {
    Png,
    #[value(alias = "jpg")]
    Jpeg,
    Gif,
    Webp,
    Bmp,
    Tiff,
}

impl OutputFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Gif => "gif",
            Self::Webp => "webp",
            Self::Bmp => "bmp",
            Self::Tiff => "tiff",
        }
    }

    /// Infer a format from a file extension (case-insensitive).
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.to_ascii_lowercase().as_str() {
            "png" => Some(Self::Png),
            "jpg" | "jpeg" => Some(Self::Jpeg),
            "gif" => Some(Self::Gif),
            "webp" => Some(Self::Webp),
            "bmp" => Some(Self::Bmp),
            "tif" | "tiff" => Some(Self::Tiff),
            _ => None,
        }
    }

    fn supports_16bit(self) -> bool {
        matches!(self, Self::Png | Self::Tiff)
    }

    fn supports_alpha(self) -> bool {
        !matches!(self, Self::Jpeg)
    }
}

/// Encoder settings.
#[derive(Debug, Clone, Copy)]
pub struct ConvertOptions {
    /// JPEG quality, 1-100. Ignored for other formats (WebP is always lossless).
    pub quality: u8,
}

impl Default for ConvertOptions {
    fn default() -> Self {
        Self { quality: 90 }
    }
}

/// Returns true if the path has a HEIC/HEIF extension.
pub fn is_heic_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| matches!(e.to_ascii_lowercase().as_str(), "heic" | "heif" | "hif"))
        .unwrap_or(false)
}

/// Path of the converted file: same stem as `input`, new extension, placed in
/// `out_dir` if given, otherwise alongside the input.
pub fn default_output_path(input: &Path, format: OutputFormat, out_dir: Option<&Path>) -> PathBuf {
    let file_name = input.with_extension(format.extension());
    let file_name = file_name.file_name().expect("input has a file name");
    match out_dir {
        Some(dir) => dir.join(file_name),
        None => input.with_file_name(file_name),
    }
}

fn register_hooks() {
    static ONCE: Once = Once::new();
    ONCE.call_once(libheif_rs::integration::image::register_all_decoding_hooks);
}

/// Decode a HEIC/HEIF file into memory. Rotation/mirroring stored in the
/// container is applied by libheif, so the result is upright.
pub fn decode_heic(input: &Path) -> Result<DynamicImage> {
    register_hooks();
    let reader = ImageReader::open(input)
        .with_context(|| format!("cannot open {}", input.display()))?
        .with_guessed_format()
        .with_context(|| format!("cannot sniff format of {}", input.display()))?;
    reader
        .decode()
        .with_context(|| format!("cannot decode {}", input.display()))
}

/// Drop bit depth or alpha where the target format cannot represent them.
fn normalize(img: DynamicImage, format: OutputFormat) -> DynamicImage {
    use image::ColorType::*;
    let color = img.color();
    let is_16 = matches!(color, L16 | La16 | Rgb16 | Rgba16);
    let has_alpha = color.has_alpha();
    let wants_8 = is_16 && !format.supports_16bit();
    let wants_opaque = has_alpha && !format.supports_alpha();

    match (wants_8, wants_opaque) {
        (false, false) => img,
        (true, false) => {
            if has_alpha {
                DynamicImage::ImageRgba8(img.into_rgba8())
            } else {
                DynamicImage::ImageRgb8(img.into_rgb8())
            }
        }
        (false, true) => {
            if is_16 {
                DynamicImage::ImageRgb16(img.into_rgb16())
            } else {
                DynamicImage::ImageRgb8(img.into_rgb8())
            }
        }
        (true, true) => DynamicImage::ImageRgb8(img.into_rgb8()),
    }
}

/// Encode `img` to `output` in the given format.
pub fn encode(
    img: DynamicImage,
    output: &Path,
    format: OutputFormat,
    opts: &ConvertOptions,
) -> Result<()> {
    if !(1..=100).contains(&opts.quality) {
        bail!("quality must be between 1 and 100, got {}", opts.quality);
    }
    let img = normalize(img, format);
    let file =
        File::create(output).with_context(|| format!("cannot create {}", output.display()))?;
    let mut w = BufWriter::new(file);

    let result = match format {
        OutputFormat::Jpeg => {
            img.write_with_encoder(JpegEncoder::new_with_quality(&mut w, opts.quality))
        }
        OutputFormat::Webp => img.write_with_encoder(WebPEncoder::new_lossless(&mut w)),
        OutputFormat::Gif => {
            let mut enc = GifEncoder::new(&mut w);
            enc.encode_frame(image::Frame::new(img.into_rgba8()))
        }
        OutputFormat::Png => img.write_to(&mut w, ImageFormat::Png),
        OutputFormat::Bmp => img.write_to(&mut w, ImageFormat::Bmp),
        OutputFormat::Tiff => img.write_to(&mut w, ImageFormat::Tiff),
    };
    result.with_context(|| format!("cannot encode {}", output.display()))
}

/// Convert one HEIC/HEIF file to `output`.
pub fn convert_file(
    input: &Path,
    output: &Path,
    format: OutputFormat,
    opts: &ConvertOptions,
) -> Result<()> {
    let img = decode_heic(input)?;
    encode(img, output, format, opts)
}

use super::{CropRect, OutputFormat, ResolutionMode, Settings};
use anyhow::{bail, Context, Result};
use image::{codecs::jpeg::JpegEncoder, ImageEncoder, Rgba, RgbaImage};
use std::{fs::File, io::BufWriter, path::Path};

/// Applies crop and signed padding to a new buffer without resampling. The source is never modified.
/// This is the preview path: output sizing is applied separately so the live preview can stretch
/// the cached buffer instead of re-resampling pixels on every resolution edit.
pub fn compose_image(source: &RgbaImage, settings: &Settings) -> Result<RgbaImage> {
    if source.width() == 0 || source.height() == 0 {
        bail!("The source image is empty");
    }

    let bounds = normalized_crop(source, settings)?;
    let mut image =
        image::imageops::crop_imm(source, bounds.x, bounds.y, bounds.width, bounds.height)
            .to_image();

    if settings.padding < 0 {
        let inset = settings.padding.unsigned_abs();
        if inset.saturating_mul(2) >= image.width() || inset.saturating_mul(2) >= image.height() {
            bail!("Negative padding removes the entire image");
        }
        image = image::imageops::crop_imm(
            &image,
            inset,
            inset,
            image.width() - inset * 2,
            image.height() - inset * 2,
        )
        .to_image();
    } else if settings.padding > 0 {
        let pad = settings.padding as u32;
        let width = image
            .width()
            .checked_add(pad.saturating_mul(2))
            .context("Padded image is too large")?;
        let height = image
            .height()
            .checked_add(pad.saturating_mul(2))
            .context("Padded image is too large")?;
        validate_dimensions(width, height)?;
        let mut padded = RgbaImage::from_pixel(width, height, Rgba(settings.background));
        image::imageops::overlay(&mut padded, &image, i64::from(pad), i64::from(pad));
        image = padded;
    }

    Ok(image)
}

/// Applies crop, signed padding, and output sizing to a new buffer. The source is never modified.
pub fn process_image(source: &RgbaImage, settings: &Settings) -> Result<RgbaImage> {
    let mut image = compose_image(source, settings)?;
    let (width, height) = target_dimensions(image.dimensions(), settings);
    validate_dimensions(width, height)?;
    if (width, height) != image.dimensions() {
        image =
            image::imageops::resize(&image, width, height, image::imageops::FilterType::Lanczos3);
    }
    Ok(image)
}

/// Maps a composed buffer's size through the settings' resolution mode.
fn target_dimensions(size: (u32, u32), settings: &Settings) -> (u32, u32) {
    let (width, height) = size;
    match settings.resolution {
        ResolutionMode::Original => (width, height),
        ResolutionMode::Scale { factor } => (
            ((width as f32 * factor).round() as u32).max(1),
            ((height as f32 * factor).round() as u32).max(1),
        ),
        ResolutionMode::Preset { width, height } | ResolutionMode::Manual { width, height } => {
            (width, height)
        }
    }
}

/// Computes final dimensions without allocating or resampling pixels, for live status display.
pub fn output_dimensions(source: &RgbaImage, settings: &Settings) -> Result<(u32, u32)> {
    if source.width() == 0 || source.height() == 0 {
        bail!("The source image is empty");
    }
    let bounds = normalized_crop(source, settings)?;
    let (mut width, mut height) = (bounds.width, bounds.height);
    if settings.padding < 0 {
        let inset = settings.padding.unsigned_abs();
        if inset.saturating_mul(2) >= width || inset.saturating_mul(2) >= height {
            bail!("Negative padding removes the entire image");
        }
        width -= inset * 2;
        height -= inset * 2;
    } else {
        let pad = settings.padding as u32;
        width = width
            .checked_add(pad.saturating_mul(2))
            .context("Padded image is too large")?;
        validate_dimensions(width, height)?;
        height = height
            .checked_add(pad.saturating_mul(2))
            .context("Padded image is too large")?;
    }
    let dimensions = target_dimensions((width, height), settings);
    validate_dimensions(dimensions.0, dimensions.1)?;
    Ok(dimensions)
}

fn normalized_crop(source: &RgbaImage, settings: &Settings) -> Result<CropRect> {
    let crop = settings
        .crop
        .map(|crop| crop.clamped(source.width(), source.height()))
        .unwrap_or(CropRect {
            x: 0,
            y: 0,
            width: source.width(),
            height: source.height(),
        });
    Ok(crop)
}

fn validate_dimensions(width: u32, height: u32) -> Result<()> {
    if width == 0
        || height == 0
        || width > 16_384
        || height > 16_384
        || (width as u64 * height as u64) > 100_000_000
    {
        bail!("Requested output dimensions are too large");
    }
    Ok(())
}

pub fn export_image(image: &RgbaImage, path: &Path, settings: &Settings) -> Result<()> {
    let file =
        File::create(path).with_context(|| format!("Could not create {}", path.display()))?;
    let mut writer = BufWriter::new(file);
    match settings.format {
        OutputFormat::Png => image
            .write_to(&mut writer, image::ImageFormat::Png)
            .context("PNG export failed")?,
        OutputFormat::Jpeg => {
            let flattened = flatten(image, settings.background);
            JpegEncoder::new_with_quality(&mut writer, settings.jpeg_quality.clamp(1, 100))
                .encode_image(&image::DynamicImage::ImageRgb8(flattened))
                .context("JPEG export failed")?;
        }
        OutputFormat::Webp => {
            image::codecs::webp::WebPEncoder::new_lossless(&mut writer)
                .write_image(
                    image.as_raw(),
                    image.width(),
                    image.height(),
                    image::ExtendedColorType::Rgba8,
                )
                .context("WebP export failed")?;
        }
        OutputFormat::Ico => {
            if image.width() > 256 || image.height() > 256 {
                bail!("ICO images must be 256 × 256 pixels or smaller; change the output size in settings");
            }
            image::codecs::ico::IcoEncoder::new(&mut writer)
                .write_image(
                    image.as_raw(),
                    image.width(),
                    image.height(),
                    image::ExtendedColorType::Rgba8,
                )
                .context("ICO export failed")?;
        }
    }
    Ok(())
}

fn flatten(image: &RgbaImage, background: [u8; 4]) -> image::RgbImage {
    image::ImageBuffer::from_fn(image.width(), image.height(), |x, y| {
        let source = image.get_pixel(x, y).0;
        let alpha = u16::from(source[3]);
        let channel = |index: usize| {
            ((u16::from(source[index]) * alpha
                + u16::from(background[index]) * (255 - alpha)
                + 127)
                / 255) as u8
        };
        image::Rgb([channel(0), channel(1), channel(2)])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_and_positive_padding_are_non_destructive() {
        let source = RgbaImage::from_pixel(8, 6, Rgba([20, 30, 40, 255]));
        let settings = Settings {
            crop: Some(CropRect {
                x: 2,
                y: 1,
                width: 4,
                height: 3,
            }),
            padding: 2,
            background: [1, 2, 3, 255],
            ..Settings::default()
        };
        let result = process_image(&source, &settings).unwrap();
        assert_eq!(result.dimensions(), (8, 7));
        assert_eq!(result.get_pixel(0, 0).0, [1, 2, 3, 255]);
        assert_eq!(source.dimensions(), (8, 6));
    }

    #[test]
    fn negative_padding_crops_inward() {
        let source = RgbaImage::from_pixel(10, 8, Rgba([0, 0, 0, 255]));
        let result = process_image(
            &source,
            &Settings {
                padding: -2,
                ..Settings::default()
            },
        )
        .unwrap();
        assert_eq!(result.dimensions(), (6, 4));
    }

    #[test]
    fn compose_image_keeps_natural_size_while_process_image_scales() {
        let source = RgbaImage::from_pixel(8, 6, Rgba([10, 20, 30, 255]));
        let settings = Settings {
            resolution: ResolutionMode::Scale { factor: 2.0 },
            ..Settings::default()
        };
        // The preview buffer keeps its natural size so the UI can stretch it instead.
        assert_eq!(
            compose_image(&source, &settings).unwrap().dimensions(),
            (8, 6)
        );
        // The export path still applies the requested scale.
        assert_eq!(
            process_image(&source, &settings).unwrap().dimensions(),
            (16, 12)
        );
    }

    #[test]
    fn output_dimensions_match_the_processed_buffer() {
        let source = RgbaImage::from_pixel(20, 12, Rgba([0, 0, 0, 255]));
        let settings = Settings {
            crop: Some(CropRect {
                x: 4,
                y: 2,
                width: 10,
                height: 8,
            }),
            padding: 3,
            resolution: ResolutionMode::Scale { factor: 2.0 },
            ..Settings::default()
        };
        assert_eq!(
            output_dimensions(&source, &settings).unwrap(),
            process_image(&source, &settings).unwrap().dimensions()
        );
    }
}

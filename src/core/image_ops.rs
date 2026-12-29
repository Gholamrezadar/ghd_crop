use super::{CropRect, OutputFormat, ResolutionMode, Settings};
use anyhow::{bail, Context, Result};
use image::{codecs::jpeg::JpegEncoder, ImageEncoder, RgbaImage};
use std::{fs::File, io::BufWriter, path::Path};

/// Resolved geometry for the resize → crop pipeline.
struct Layout {
    /// Size of the full source after the resolution step.
    resized: (u32, u32),
    /// Crop rectangle mapped into resized-image coordinates.
    crop: CropRect,
}

/// Computes the resize target and maps the crop rectangle proportionally into it.
/// Both the export path and the live dimension readout use this so they always agree.
/// Crop happens *after* resize: the crop rect is stored in source coordinates and is
/// scaled into the resized image, so a preset/manual size describes the full image
/// and the crop then cuts a region out of it.
fn layout(source: &RgbaImage, settings: &Settings) -> Result<Layout> {
    if source.width() == 0 || source.height() == 0 {
        bail!("The source image is empty");
    }
    let resized = target_dimensions(source.dimensions(), settings);
    validate_dimensions(resized.0, resized.1)?;
    let crop = normalized_crop(source, settings)?;
    // Map the crop's edges (not just its size) so it can never exceed the resized bounds.
    let scale_x = resized.0 as f64 / f64::from(source.width());
    let scale_y = resized.1 as f64 / f64::from(source.height());
    let x = (crop.x as f64 * scale_x)
        .round()
        .clamp(0.0, resized.0 as f64 - 1.0) as u32;
    let x_end = ((crop.x + crop.width) as f64 * scale_x)
        .round()
        .clamp(x as f64 + 1.0, resized.0 as f64) as u32;
    let y = (crop.y as f64 * scale_y)
        .round()
        .clamp(0.0, resized.1 as f64 - 1.0) as u32;
    let y_end = ((crop.y + crop.height) as f64 * scale_y)
        .round()
        .clamp(y as f64 + 1.0, resized.1 as f64) as u32;
    Ok(Layout {
        resized,
        crop: CropRect {
            x,
            y,
            width: x_end - x,
            height: y_end - y,
        },
    })
}

/// Preview path: applies the crop at natural resolution, without resampling.
/// The resolution step is represented on screen by stretching this cached buffer, so
/// editing the output size never forces an expensive re-composite.
pub fn compose_image(source: &RgbaImage, settings: &Settings) -> Result<RgbaImage> {
    if source.width() == 0 || source.height() == 0 {
        bail!("The source image is empty");
    }
    let bounds = normalized_crop(source, settings)?;
    Ok(
        image::imageops::crop_imm(source, bounds.x, bounds.y, bounds.width, bounds.height)
            .to_image(),
    )
}

/// Export path: resizes the full source to the target resolution, then crops the
/// mapped region — in that order. The source is never modified.
pub fn process_image(source: &RgbaImage, settings: &Settings) -> Result<RgbaImage> {
    let layout = layout(source, settings)?;
    // 1. Resize the whole source to the requested output resolution.
    let image = if layout.resized != source.dimensions() {
        image::imageops::resize(
            source,
            layout.resized.0,
            layout.resized.1,
            image::imageops::FilterType::Lanczos3,
        )
    } else {
        source.clone()
    };
    // 2. Crop the region mapped into the resized image.
    let crop = layout.crop;
    Ok(image::imageops::crop_imm(&image, crop.x, crop.y, crop.width, crop.height).to_image())
}

/// Maps a size through the settings' resolution mode. Shared by the export
/// path and the toolbar's W/H readout so both always agree on the target size.
pub fn target_dimensions(size: (u32, u32), settings: &Settings) -> (u32, u32) {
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

/// Computes final dimensions without allocating or resampling pixels, for live status
/// display. Mirrors `process_image` exactly so the status bar never lies.
pub fn output_dimensions(source: &RgbaImage, settings: &Settings) -> Result<(u32, u32)> {
    let layout = layout(source, settings)?;
    validate_dimensions(layout.crop.width, layout.crop.height)?;
    Ok((layout.crop.width, layout.crop.height))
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
    use image::Rgba;

    #[test]
    fn crop_is_non_destructive() {
        let source = RgbaImage::from_pixel(8, 6, Rgba([20, 30, 40, 255]));
        let settings = Settings {
            crop: Some(CropRect {
                x: 2,
                y: 1,
                width: 4,
                height: 3,
            }),
            // Crop at the source resolution; the default "Pixels" mode would
            // otherwise carry the 0 × 0 unset sentinel.
            resolution: ResolutionMode::Original,
            ..Settings::default()
        };
        let result = process_image(&source, &settings).unwrap();
        // The crop cuts the requested region out of the full source...
        assert_eq!(result.dimensions(), (4, 3));
        // ...while the in-memory source stays untouched.
        assert_eq!(source.dimensions(), (8, 6));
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
            resolution: ResolutionMode::Scale { factor: 2.0 },
            ..Settings::default()
        };
        assert_eq!(
            output_dimensions(&source, &settings).unwrap(),
            process_image(&source, &settings).unwrap().dimensions()
        );
    }

    #[test]
    fn scale_factor_maps_the_crop_proportionally() {
        let source = RgbaImage::from_pixel(100, 100, Rgba([0, 0, 0, 255]));
        let settings = Settings {
            crop: Some(CropRect {
                x: 10,
                y: 10,
                width: 40,
                height: 40,
            }),
            resolution: ResolutionMode::Scale { factor: 2.0 },
            ..Settings::default()
        };
        // Resize to 200×200, then the crop maps to (20, 20, 80, 80).
        let result = process_image(&source, &settings).unwrap();
        assert_eq!(result.dimensions(), (80, 80));
        assert_eq!(output_dimensions(&source, &settings).unwrap(), (80, 80));
    }

    #[test]
    fn preset_resize_happens_before_crop() {
        let source = RgbaImage::from_pixel(100, 100, Rgba([0, 0, 0, 255]));
        let settings = Settings {
            crop: Some(CropRect {
                x: 25,
                y: 25,
                width: 50,
                height: 50,
            }),
            resolution: ResolutionMode::Preset {
                width: 200,
                height: 200,
            },
            ..Settings::default()
        };
        // The preset describes the full image (200×200); the crop then cuts the
        // mapped (50, 50, 100, 100) region out of it, so the output is 100×100.
        let result = process_image(&source, &settings).unwrap();
        assert_eq!(result.dimensions(), (100, 100));
        assert_eq!(output_dimensions(&source, &settings).unwrap(), (100, 100));
    }

    #[test]
    fn manual_size_describes_the_full_image_before_crop() {
        let source = RgbaImage::from_pixel(80, 60, Rgba([0, 0, 0, 255]));
        let settings = Settings {
            crop: Some(CropRect {
                x: 20,
                y: 15,
                width: 40,
                height: 30,
            }),
            resolution: ResolutionMode::Manual {
                width: 160,
                height: 120,
            },
            ..Settings::default()
        };
        // Resize 80×60 → 160×120 (2× both axes); the crop maps to (40, 30, 80, 60).
        let result = process_image(&source, &settings).unwrap();
        assert_eq!(result.dimensions(), (80, 60));
        assert_eq!(output_dimensions(&source, &settings).unwrap(), (80, 60));
    }
}

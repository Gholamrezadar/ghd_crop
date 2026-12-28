//! Small command-line adapter over the shared image-processing core.

use crate::core::{
    export_image, load_settings, process_image, save_settings, CropRect, OutputFormat,
    ResolutionMode,
};
use anyhow::{Context, Result};
use clap::Parser;
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "ghd_crop",
    about = "Crop and export an image without opening the GUI"
)]
pub struct Args {
    /// Source image to process
    #[arg(long)]
    input: PathBuf,
    /// Destination image path
    #[arg(long)]
    output: PathBuf,
    /// Output format: png, jpeg, webp, or ico (otherwise inferred from destination)
    #[arg(long)]
    format: Option<String>,
    /// JPEG quality from 1 to 100
    #[arg(long)]
    quality: Option<u8>,
    /// Uniform padding in pixels. Negative values crop inward
    #[arg(long)]
    padding: Option<i32>,
    /// Scale output width and height (for example, 0.5 or 2)
    #[arg(long)]
    scale: Option<f32>,
    /// Exact output size as WIDTHxHEIGHT (for example, 1280x720)
    #[arg(long, value_parser = parse_dimensions)]
    size: Option<(u32, u32)>,
    /// Crop rectangle as X,Y,WIDTH,HEIGHT
    #[arg(long, value_parser = parse_crop)]
    crop: Option<CropRect>,
}

/// Parses positive `WIDTHxHEIGHT` dimensions supplied to the CLI.
fn parse_dimensions(value: &str) -> Result<(u32, u32), String> {
    let (width, height) = value.split_once('x').ok_or("expected WIDTHxHEIGHT")?;
    let width = width.parse::<u32>().map_err(|_| "invalid width")?;
    let height = height.parse::<u32>().map_err(|_| "invalid height")?;
    if width == 0 || height == 0 {
        return Err("dimensions must be greater than zero".into());
    }
    Ok((width, height))
}

/// Parses a non-empty comma-separated crop rectangle.
fn parse_crop(value: &str) -> Result<CropRect, String> {
    let values = value
        .split(',')
        .map(str::parse::<u32>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "expected non-negative X,Y,WIDTH,HEIGHT")?;
    if values.len() != 4 || values[2] == 0 || values[3] == 0 {
        return Err("expected X,Y,WIDTH,HEIGHT with non-zero size".into());
    }
    Ok(CropRect {
        x: values[0],
        y: values[1],
        width: values[2],
        height: values[3],
    })
}

/// Returns CLI arguments only when command-line mode was explicitly requested.
pub fn parse() -> Result<Option<Args>> {
    if std::env::args_os().len() == 1 {
        return Ok(None);
    }
    Ok(Some(Args::parse()))
}

/// Runs image processing through the shared core and remembers the chosen settings.
pub fn run(args: Args) -> Result<()> {
    let mut settings = load_settings();
    if let Some(format) = args.format.as_deref() {
        settings.format = OutputFormat::from_extension(format)
            .with_context(|| format!("Unsupported output format: {format}"))?;
    } else if let Some(extension) = args.output.extension().and_then(|value| value.to_str()) {
        if let Some(format) = OutputFormat::from_extension(extension) {
            settings.format = format;
        }
    }
    if let Some(quality) = args.quality {
        settings.jpeg_quality = quality.clamp(1, 100);
    }
    if let Some(padding) = args.padding {
        settings.padding = padding;
    }
    if let Some(scale) = args.scale {
        settings.resolution = ResolutionMode::Scale { factor: scale };
    }
    if let Some((width, height)) = args.size {
        settings.resolution = ResolutionMode::Manual { width, height };
    }
    if let Some(crop) = args.crop {
        settings.crop = Some(crop);
    }
    settings = settings.sanitized();

    let source = image::open(&args.input)
        .with_context(|| format!("Could not read {}", args.input.display()))?
        .to_rgba8();
    let processed = process_image(&source, &settings)?;
    export_image(&processed, &args.output, &settings)?;
    save_settings(&settings).context("Image saved, but settings could not be remembered")?;
    println!(
        "Saved {} × {} image to {}",
        processed.width(),
        processed.height(),
        args.output.display()
    );
    Ok(())
}

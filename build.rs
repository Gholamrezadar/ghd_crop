//! Build script: rasterizes the bundled SVG toolbar icons into small PNGs.
//!
//! The SVG files in `assets/icons` remain the source of truth. This script
//! renders each one to a 64×64 straight-alpha white RGBA PNG under `OUT_DIR`,
//! which the app embeds with `include_bytes!` and uploads as a tintable texture.
//!
//! Doing this at build time keeps the ~1.3 MiB `resvg` renderer out of the
//! shipped binary (build-dependencies are never linked into the final exe)
//! while preserving the exact runtime appearance. To change an icon, edit its
//! SVG and rebuild — this script re-runs automatically.

use std::{fs, path::PathBuf};

/// Texture size every icon is rasterized to. The app decodes these PNGs at
/// their stored size, so this is the single source of truth for icon resolution.
const ICON_TEXTURE_SIZE: u32 = 64;

/// The toolbar icons, matching the fields of `ToolbarIcons`.
const ICONS: [&str; 7] = ["new", "paste", "save", "settings", "crop", "reset", "link"];

fn main() {
    // Only re-run this script when an SVG source actually changes.
    println!("cargo:rerun-if-changed=assets/icons");

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let icons_dir = manifest_dir.join("assets").join("icons");
    let out_icons =
        PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR is set by Cargo")).join("icons");
    fs::create_dir_all(&out_icons).expect("could not create OUT_DIR/icons");

    for name in ICONS {
        let svg_path = icons_dir.join(format!("{name}.svg"));
        let svg = fs::read_to_string(&svg_path).unwrap_or_else(|error| {
            panic!("could not read icon source {}\n{error}", svg_path.display())
        });
        let png = rasterize_icon(&svg).unwrap_or_else(|error| {
            panic!("could not rasterize icon {}\n{error}", svg_path.display())
        });
        let png_path = out_icons.join(format!("{name}.png"));
        fs::write(&png_path, png)
            .unwrap_or_else(|error| panic!("could not write {}\n{error}", png_path.display()));
    }
}

/// Renders one SVG into a 64×64 straight-alpha white RGBA PNG.
///
/// This mirrors the previous runtime rasterization byte-for-byte so the icons
/// look exactly the same as before.
fn rasterize_icon(svg: &str) -> Result<Vec<u8>, String> {
    // Match the app's historical tweaks: white strokes (egui tints them at draw
    // time) and slightly thinner strokes so they stay delicate at toolbar size.
    let svg = svg
        .replace("currentColor", "#FFFFFF")
        .replace("stroke-width=\"2\"", "stroke-width=\"1.5\"");

    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default())
        .map_err(|error| format!("invalid SVG: {error}"))?;
    let size = tree.size();
    let max_dimension = size.width().max(size.height());
    if max_dimension <= 0.0 {
        return Err("SVG has zero dimensions".into());
    }
    let scale = ICON_TEXTURE_SIZE as f32 / max_dimension;

    let mut pixmap = resvg::tiny_skia::Pixmap::new(ICON_TEXTURE_SIZE, ICON_TEXTURE_SIZE)
        .ok_or_else(|| "could not allocate icon pixmap".to_string())?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );

    let mut rgba = pixmap.take();
    // resvg outputs premultiplied alpha; PNG (and egui) expect straight alpha.
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let alpha = pixel[3];
        if alpha == 0 {
            pixel.copy_from_slice(&[0, 0, 0, 0]);
        } else if alpha < 255 {
            for channel in &mut pixel[..3] {
                *channel = ((u16::from(*channel) * 255 + u16::from(alpha) / 2) / u16::from(alpha))
                    .min(255) as u8;
            }
        }
    }

    // Encode the straight-alpha buffer as a PNG using the same encoder API the
    // app already uses for its WebP/ICO exports.
    let mut png = Vec::new();
    use image::{codecs::png::PngEncoder, ImageEncoder};
    // `write_image` consumes the encoder, so no `mut` binding is needed.
    PngEncoder::new(&mut png)
        .write_image(
            &rgba,
            ICON_TEXTURE_SIZE,
            ICON_TEXTURE_SIZE,
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|error| format!("PNG encoding failed: {error}"))?;
    Ok(png)
}

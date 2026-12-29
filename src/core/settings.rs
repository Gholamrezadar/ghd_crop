use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CropRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl CropRect {
    pub fn clamped(self, width: u32, height: u32) -> Self {
        let width = width.max(1);
        let height = height.max(1);
        let crop_width = self.width.max(1).min(width);
        let crop_height = self.height.max(1).min(height);
        // Keep as much of a remembered crop as possible when a new image is smaller.
        let x = self.x.min(width.saturating_sub(crop_width));
        let y = self.y.min(height.saturating_sub(crop_height));
        Self {
            x,
            y,
            width: crop_width,
            height: crop_height,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    #[default]
    Png,
    Jpeg,
    Webp,
    Ico,
}

impl OutputFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
            Self::Ico => "ico",
        }
    }

    pub fn from_extension(extension: &str) -> Option<Self> {
        match extension.to_ascii_lowercase().as_str() {
            "png" => Some(Self::Png),
            "jpg" | "jpeg" => Some(Self::Jpeg),
            "webp" => Some(Self::Webp),
            "ico" => Some(Self::Ico),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum ResolutionMode {
    Original,
    Scale {
        factor: f32,
    },
    Preset {
        width: u32,
        height: u32,
    },
    /// Default output mode ("Pixels"). The `0 × 0` size is an "unset" sentinel:
    /// the GUI seeds it with the loaded image's native size on first load, so a
    /// fresh start exports at the source resolution. Any other size is a
    /// user-chosen output size and is never overwritten.
    Manual {
        width: u32,
        height: u32,
    },
}

impl Default for ResolutionMode {
    fn default() -> Self {
        // The 0 × 0 "unset" sentinel; the GUI seeds it with the image's native size.
        Self::Manual {
            width: 0,
            height: 0,
        }
    }
}

/// Factory preset output sizes. Seeds `Settings::resolution_presets`, the
/// user-editable list of quick-pick sizes shown as plain `W × H` pairs.
pub const DEFAULT_RESOLUTION_PRESETS: [(u32, u32); 5] = [
    (1280, 720),
    (1920, 1080),
    (2560, 1440),
    (3840, 2160),
    (1024, 1024),
];

/// Upper bound on the user-editable preset list, so the dropdown stays usable.
pub const MAX_RESOLUTION_PRESETS: usize = 24;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub format: OutputFormat,
    pub jpeg_quality: u8,
    pub resolution: ResolutionMode,
    /// User-editable preset output sizes offered by the resolution dropdowns.
    /// Entries are plain `W × H` pairs; the toolbar can save the current size
    /// as a new preset and remove any entry. Persisted across sessions.
    pub resolution_presets: Vec<(u32, u32)>,
    /// When true, editing the toolbar's W or H input scales the other dimension
    /// proportionally (constrained aspect ratio). The dimensions in `resolution`
    /// remain the single source of truth.
    pub resolution_link: bool,
    pub background: [u8; 4],
    pub crop: Option<CropRect>,
    /// When true, editing one crop-margin input moves all four sides together:
    /// dragging shifts every side by the same delta, typing sets every side to
    /// the entered value. The margins in `crop` remain the single source of truth.
    pub crop_link: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            format: OutputFormat::Png,
            jpeg_quality: 92,
            // "Pixels" is the default mode. 0 × 0 marks the size as unset so the
            // GUI can seed it with the loaded image's native resolution.
            resolution: ResolutionMode::Manual {
                width: 0,
                height: 0,
            },
            resolution_presets: DEFAULT_RESOLUTION_PRESETS.to_vec(),
            resolution_link: false,
            background: [0, 0, 0, 255],
            crop: None,
            crop_link: false,
        }
    }
}

impl Settings {
    pub fn sanitized(mut self) -> Self {
        self.jpeg_quality = self.jpeg_quality.clamp(1, 100);
        // Preset list: clamp dimensions into the valid range, drop duplicates,
        // and cap the length so a hand-edited file cannot bloat the dropdown.
        let mut cleaned = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for (width, height) in self.resolution_presets.drain(..) {
            if cleaned.len() >= MAX_RESOLUTION_PRESETS {
                break;
            }
            let entry = (width.clamp(1, 16_384), height.clamp(1, 16_384));
            if seen.insert(entry) {
                cleaned.push(entry);
            }
        }
        self.resolution_presets = cleaned;
        self.resolution = match self.resolution {
            ResolutionMode::Scale { factor } if factor.is_finite() => ResolutionMode::Scale {
                factor: factor.clamp(0.01, 16.0),
            },
            ResolutionMode::Scale { .. } => ResolutionMode::Original,
            ResolutionMode::Preset { width, height } => ResolutionMode::Preset {
                width: width.clamp(1, 16_384),
                height: height.clamp(1, 16_384),
            },
            // Keep the 0 × 0 "unset" sentinel intact; clamp only real sizes.
            ResolutionMode::Manual {
                width: 0,
                height: 0,
            } => ResolutionMode::Manual {
                width: 0,
                height: 0,
            },
            ResolutionMode::Manual { width, height } => ResolutionMode::Manual {
                width: width.clamp(1, 16_384),
                height: height.clamp(1, 16_384),
            },
            ResolutionMode::Original => ResolutionMode::Original,
        };
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Settings files written before `resolution_link` existed must still load,
    /// falling back to the factory default for the missing field.
    #[test]
    fn legacy_settings_without_resolution_link_load_with_defaults() {
        let text = "
            format = 'png'
            jpeg_quality = 92
            background = [0, 0, 0, 255]

            [resolution]
            mode = 'original'
        ";
        let settings: Settings = toml::from_str(text).unwrap();
        assert!(!settings.resolution_link);
        assert_eq!(settings.resolution, ResolutionMode::Original);
    }

    /// `resolution_link` survives a save/load round trip.
    #[test]
    fn resolution_link_round_trips() {
        let settings = Settings {
            resolution_link: true,
            ..Settings::default()
        };
        let text = toml::to_string(&settings).unwrap();
        let loaded: Settings = toml::from_str(&text).unwrap();
        assert!(loaded.resolution_link);
    }

    /// Settings files written before `resolution_presets` existed still load,
    /// falling back to the factory preset list.
    #[test]
    fn legacy_settings_get_factory_presets() {
        let text = "
            format = 'png'
            jpeg_quality = 92
            background = [0, 0, 0, 255]

            [resolution]
            mode = 'original'
        ";
        let settings: Settings = toml::from_str(text).unwrap();
        assert_eq!(
            settings.resolution_presets,
            DEFAULT_RESOLUTION_PRESETS.to_vec()
        );
    }

    /// A user-edited preset list survives a save/load round trip.
    #[test]
    fn resolution_presets_round_trip() {
        let settings = Settings {
            resolution_presets: vec![(800, 600), (1920, 1080)],
            ..Settings::default()
        };
        let text = toml::to_string(&settings).unwrap();
        let loaded: Settings = toml::from_str(&text).unwrap();
        assert_eq!(loaded.resolution_presets, vec![(800, 600), (1920, 1080)]);
    }

    /// `sanitized` clamps preset dimensions into the valid range, drops
    /// duplicates, and caps the list length.
    #[test]
    fn sanitized_cleans_resolution_presets() {
        let settings = Settings {
            resolution_presets: vec![
                (0, 720),
                (20_000, 1080),
                (1920, 1080),
                (1920, 1080), // duplicate
            ],
            ..Settings::default()
        };
        assert_eq!(
            settings.sanitized().resolution_presets,
            vec![(1, 720), (16_384, 1080), (1920, 1080)]
        );
        // An oversized list is truncated to the cap, keeping the first entries.
        let many: Vec<(u32, u32)> = (1..=40).map(|i| (100 + i, 100)).collect();
        let settings = Settings {
            resolution_presets: many,
            ..Settings::default()
        };
        let cleaned = settings.sanitized();
        assert_eq!(cleaned.resolution_presets.len(), MAX_RESOLUTION_PRESETS);
        assert_eq!(cleaned.resolution_presets[0], (101, 100));
    }

    /// The factory default is the "Pixels" mode carrying the 0 × 0 unset
    /// sentinel, which the GUI seeds with the loaded image's native size.
    #[test]
    fn default_resolution_is_unset_pixels_sentinel() {
        assert_eq!(
            Settings::default().resolution,
            ResolutionMode::Manual {
                width: 0,
                height: 0
            }
        );
        assert_eq!(
            ResolutionMode::default(),
            ResolutionMode::Manual {
                width: 0,
                height: 0
            }
        );
    }

    /// `sanitized` keeps the exact 0 × 0 unset sentinel intact, but clamps real
    /// Manual sizes (including partial zeros) into the valid range.
    #[test]
    fn sanitized_preserves_unset_sentinel_and_clamps_real_sizes() {
        let unset = Settings {
            resolution: ResolutionMode::Manual {
                width: 0,
                height: 0,
            },
            ..Settings::default()
        };
        assert_eq!(
            unset.sanitized().resolution,
            ResolutionMode::Manual {
                width: 0,
                height: 0
            }
        );
        let partial = Settings {
            resolution: ResolutionMode::Manual {
                width: 99_999,
                height: 0,
            },
            ..Settings::default()
        };
        assert_eq!(
            partial.sanitized().resolution,
            ResolutionMode::Manual {
                width: 16_384,
                height: 1
            }
        );
    }
}

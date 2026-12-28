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

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum ResolutionMode {
    #[default]
    Original,
    Scale {
        factor: f32,
    },
    Preset {
        width: u32,
        height: u32,
    },
    Manual {
        width: u32,
        height: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub format: OutputFormat,
    pub jpeg_quality: u8,
    pub resolution: ResolutionMode,
    pub padding: i32,
    pub background: [u8; 4],
    pub crop: Option<CropRect>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            format: OutputFormat::Png,
            jpeg_quality: 92,
            resolution: ResolutionMode::Original,
            padding: 0,
            background: [0, 0, 0, 255],
            crop: None,
        }
    }
}

impl Settings {
    pub fn sanitized(mut self) -> Self {
        self.jpeg_quality = self.jpeg_quality.clamp(1, 100);
        self.padding = self.padding.clamp(-8192, 8192);
        self.resolution = match self.resolution {
            ResolutionMode::Scale { factor } if factor.is_finite() => ResolutionMode::Scale {
                factor: factor.clamp(0.01, 16.0),
            },
            ResolutionMode::Scale { .. } => ResolutionMode::Original,
            ResolutionMode::Preset { width, height } => ResolutionMode::Preset {
                width: width.clamp(1, 16_384),
                height: height.clamp(1, 16_384),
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

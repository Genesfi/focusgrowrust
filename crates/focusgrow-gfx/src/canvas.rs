use crate::DecodedFrame;
use anyhow::Result;

/// Cross-platform RGBA color with components in `0.0..=1.0`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const TRANSPARENT: Self = Self { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };
    pub const WHITE: Self = Self { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
    pub const BLACK: Self = Self { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };

    pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: a.clamp(0.0, 1.0),
        }
    }

    pub fn from_hex(hex: &str, alpha: f32) -> Self {
        let clean = hex.trim().trim_start_matches('#');
        if clean.len() >= 6 {
            if let (Ok(r), Ok(g), Ok(b)) = (
                u8::from_str_radix(&clean[0..2], 16),
                u8::from_str_radix(&clean[2..4], 16),
                u8::from_str_radix(&clean[4..6], 16),
            ) {
                return Self::rgba(r, g, b, alpha);
            }
        }
        Self::rgba(96, 205, 255, alpha)
    }

    pub fn contrast_fg(hex: &str) -> Self {
        let clean = hex.trim().trim_start_matches('#');
        if clean.len() >= 6 {
            if let (Ok(r), Ok(g), Ok(b)) = (
                u8::from_str_radix(&clean[0..2], 16),
                u8::from_str_radix(&clean[2..4], 16),
                u8::from_str_radix(&clean[4..6], 16),
            ) {
                let lum = (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) / 255.0;
                if lum > 0.58 {
                    return Self::rgba(14, 14, 18, 0.96);
                }
            }
        }
        Self::rgba(255, 255, 255, 0.98)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontWeight {
    Normal,
    Medium,
    SemiBold,
    Bold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Leading,
    Center,
    Trailing,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    pub weight: FontWeight,
    pub align: TextAlign,
    pub wrap: bool,
}

impl TextStyle {
    pub const fn new(size: f32, weight: FontWeight, align: TextAlign) -> Self {
        Self {
            size,
            weight,
            align,
            wrap: false,
        }
    }

    pub const fn wrapped(size: f32, weight: FontWeight, align: TextAlign) -> Self {
        Self {
            size,
            weight,
            align,
            wrap: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrokeStyle {
    pub width: f32,
    pub round_cap: bool,
    pub dash: Option<(f32, f32)>,
}

impl StrokeStyle {
    pub const fn solid(width: f32) -> Self {
        Self {
            width,
            round_cap: false,
            dash: None,
        }
    }

    pub const fn round(width: f32) -> Self {
        Self {
            width,
            round_cap: true,
            dash: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathSegment {
    MoveTo(Point),
    LineTo(Point),
    QuadTo { ctrl: Point, to: Point },
    CubicTo { c1: Point, c2: Point, to: Point },
    Close,
}

/// Cross-platform 2D canvas abstraction implemented by `D2DCanvas` (Windows) and `SkiaCanvas` (macOS/Linux/offscreen).
pub trait CanvasBackend {
    fn size(&self) -> (f32, f32);
    fn clear(&mut self, color: Color);

    fn fill_rounded_rect(&mut self, rect: Rect, radius: f32, color: Color) -> Result<()>;
    fn stroke_rounded_rect(
        &mut self,
        rect: Rect,
        radius: f32,
        color: Color,
        stroke: StrokeStyle,
    ) -> Result<()>;

    fn fill_circle(&mut self, center: Point, radius: f32, color: Color) -> Result<()>;
    fn stroke_circle(
        &mut self,
        center: Point,
        radius: f32,
        color: Color,
        stroke: StrokeStyle,
    ) -> Result<()>;

    fn draw_line(&mut self, from: Point, to: Point, color: Color, stroke: StrokeStyle)
        -> Result<()>;

    fn fill_path(&mut self, segments: &[PathSegment], color: Color) -> Result<()>;
    fn stroke_path(
        &mut self,
        segments: &[PathSegment],
        color: Color,
        stroke: StrokeStyle,
    ) -> Result<()>;

    /// Draws an arc centered at `center`, starting at `start_deg` (0 = 12 o'clock, clockwise) spanning `sweep_deg`.
    fn draw_arc(
        &mut self,
        center: Point,
        radius: f32,
        start_deg: f32,
        sweep_deg: f32,
        color: Color,
        stroke: StrokeStyle,
    ) -> Result<()>;

    fn draw_text(&mut self, text: &str, rect: Rect, style: TextStyle, color: Color) -> Result<()>;
    fn measure_text(&self, text: &str, size: f32, weight: FontWeight) -> f32;

    fn push_clip_rect(&mut self, rect: Rect);
    fn pop_clip_rect(&mut self);

    fn draw_image_fit(
        &mut self,
        frame: &DecodedFrame,
        rect: Rect,
        corner_radius: f32,
        opacity: f32,
    ) -> Result<()>;
}

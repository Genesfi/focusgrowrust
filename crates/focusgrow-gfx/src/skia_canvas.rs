use crate::canvas::{
    CanvasBackend, Color, FontWeight, PathSegment, Point, Rect, StrokeStyle, TextStyle,
};
use crate::DecodedFrame;
use anyhow::{anyhow, Result};
use tiny_skia::{
    FillRule, LineCap, LineJoin, Mask, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Stroke,
    StrokeDash, Transform,
};

/// Cross-platform software 2D canvas powered by `tiny-skia`.
/// Renders into a premultiplied RGBA8 framebuffer suitable for `softbuffer`, `wgpu`, Metal, or PNG export.
pub struct SkiaCanvas {
    pixmap: Pixmap,
    scale: f32,
    clip_stack: Vec<Rect>,
    clip_mask: Option<Mask>,
}

impl SkiaCanvas {
    pub fn new(width_dip: f32, height_dip: f32, dpi_scale: f32) -> Result<Self> {
        let scale = dpi_scale.max(0.5);
        let pw = (width_dip.max(1.0) * scale).round().max(1.0) as u32;
        let ph = (height_dip.max(1.0) * scale).round().max(1.0) as u32;
        let pixmap = Pixmap::new(pw, ph)
            .ok_or_else(|| anyhow!("failed to allocate SkiaCanvas pixmap {pw}x{ph}"))?;
        Ok(Self {
            pixmap,
            scale,
            clip_stack: Vec::new(),
            clip_mask: None,
        })
    }

    pub fn resize(&mut self, width_dip: f32, height_dip: f32, dpi_scale: f32) -> Result<()> {
        let scale = dpi_scale.max(0.5);
        let pw = (width_dip.max(1.0) * scale).round().max(1.0) as u32;
        let ph = (height_dip.max(1.0) * scale).round().max(1.0) as u32;
        if self.pixmap.width() != pw || self.pixmap.height() != ph {
            self.pixmap = Pixmap::new(pw, ph)
                .ok_or_else(|| anyhow!("failed to resize SkiaCanvas pixmap {pw}x{ph}"))?;
        }
        self.scale = scale;
        self.clip_stack.clear();
        self.clip_mask = None;
        Ok(())
    }

    pub fn pixel_size(&self) -> (u32, u32) {
        (self.pixmap.width(), self.pixmap.height())
    }

    /// Returns premultiplied RGBA8 pixel data.
    pub fn as_rgba_bytes(&self) -> &[u8] {
        self.pixmap.data()
    }

    fn rebuild_clip_mask(&mut self) {
        if self.clip_stack.is_empty() {
            self.clip_mask = None;
            return;
        }
        let mut combined = self.clip_stack[0];
        for r in &self.clip_stack[1..] {
            let x0 = combined.x.max(r.x);
            let y0 = combined.y.max(r.y);
            let x1 = (combined.x + combined.w).min(r.x + r.w);
            let y1 = (combined.y + combined.h).min(r.y + r.h);
            combined = Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0));
        }
        if let Some(mut mask) = Mask::new(self.pixmap.width(), self.pixmap.height()) {
            if let Some(sk_rect) = tiny_skia::Rect::from_xywh(
                combined.x * self.scale,
                combined.y * self.scale,
                combined.w.max(0.0) * self.scale,
                combined.h.max(0.0) * self.scale,
            ) {
                let path = PathBuilder::from_rect(sk_rect);
                mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
            }
            self.clip_mask = Some(mask);
        }
    }

    fn make_paint(color: Color) -> Paint<'static> {
        let mut paint = Paint::default();
        paint.set_color_rgba8(
            (color.r.clamp(0.0, 1.0) * 255.0).round() as u8,
            (color.g.clamp(0.0, 1.0) * 255.0).round() as u8,
            (color.b.clamp(0.0, 1.0) * 255.0).round() as u8,
            (color.a.clamp(0.0, 1.0) * 255.0).round() as u8,
        );
        paint.anti_alias = true;
        paint
    }

    fn make_stroke(style: StrokeStyle, scale: f32) -> Stroke {
        let mut stroke = Stroke {
            width: (style.width * scale).max(0.5),
            line_cap: if style.round_cap {
                LineCap::Round
            } else {
                LineCap::Butt
            },
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        if let Some((on, off)) = style.dash {
            stroke.dash = StrokeDash::new(vec![(on * scale).max(1.0), (off * scale).max(1.0)], 0.0);
        }
        stroke
    }

    fn rounded_rect_path(rect: Rect, radius: f32, scale: f32) -> Option<Path> {
        let x = rect.x * scale;
        let y = rect.y * scale;
        let w = rect.w * scale;
        let h = rect.h * scale;
        if w <= 0.0 || h <= 0.0 {
            return None;
        }
        let r = (radius * scale).clamp(0.0, (w * 0.5).min(h * 0.5));
        if r <= 0.1 {
            return tiny_skia::Rect::from_xywh(x, y, w, h).map(PathBuilder::from_rect);
        }
        // Cubic Bezier approximation of quarter-circle corner: k = 0.55228475
        let k = r * 0.552_284_8;
        let mut pb = PathBuilder::new();
        pb.move_to(x + r, y);
        pb.line_to(x + w - r, y);
        pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
        pb.line_to(x + w, y + h - r);
        pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
        pb.line_to(x + r, y + h);
        pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
        pb.line_to(x, y + r);
        pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
        pb.close();
        pb.finish()
    }

    fn build_path(segments: &[PathSegment], scale: f32) -> Option<Path> {
        let mut pb = PathBuilder::new();
        for seg in segments {
            match *seg {
                PathSegment::MoveTo(p) => pb.move_to(p.x * scale, p.y * scale),
                PathSegment::LineTo(p) => pb.line_to(p.x * scale, p.y * scale),
                PathSegment::QuadTo { ctrl, to } => {
                    pb.quad_to(ctrl.x * scale, ctrl.y * scale, to.x * scale, to.y * scale)
                }
                PathSegment::CubicTo { c1, c2, to } => pb.cubic_to(
                    c1.x * scale,
                    c1.y * scale,
                    c2.x * scale,
                    c2.y * scale,
                    to.x * scale,
                    to.y * scale,
                ),
                PathSegment::Close => pb.close(),
            }
        }
        pb.finish()
    }
}

impl CanvasBackend for SkiaCanvas {
    fn size(&self) -> (f32, f32) {
        (
            self.pixmap.width() as f32 / self.scale,
            self.pixmap.height() as f32 / self.scale,
        )
    }

    fn clear(&mut self, color: Color) {
        let c = tiny_skia::Color::from_rgba(
            color.r.clamp(0.0, 1.0),
            color.g.clamp(0.0, 1.0),
            color.b.clamp(0.0, 1.0),
            color.a.clamp(0.0, 1.0),
        )
        .unwrap_or(tiny_skia::Color::TRANSPARENT);
        self.pixmap.fill(c);
    }

    fn fill_rounded_rect(&mut self, rect: Rect, radius: f32, color: Color) -> Result<()> {
        if color.a <= 0.0 {
            return Ok(());
        }
        if let Some(path) = Self::rounded_rect_path(rect, radius, self.scale) {
            let paint = Self::make_paint(color);
            self.pixmap.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                self.clip_mask.as_ref(),
            );
        }
        Ok(())
    }

    fn stroke_rounded_rect(
        &mut self,
        rect: Rect,
        radius: f32,
        color: Color,
        stroke: StrokeStyle,
    ) -> Result<()> {
        if color.a <= 0.0 || stroke.width <= 0.0 {
            return Ok(());
        }
        if let Some(path) = Self::rounded_rect_path(rect, radius, self.scale) {
            let paint = Self::make_paint(color);
            let sk_stroke = Self::make_stroke(stroke, self.scale);
            self.pixmap.stroke_path(
                &path,
                &paint,
                &sk_stroke,
                Transform::identity(),
                self.clip_mask.as_ref(),
            );
        }
        Ok(())
    }

    fn fill_circle(&mut self, center: Point, radius: f32, color: Color) -> Result<()> {
        if color.a <= 0.0 || radius <= 0.0 {
            return Ok(());
        }
        if let Some(path) =
            PathBuilder::from_circle(center.x * self.scale, center.y * self.scale, radius * self.scale)
        {
            let paint = Self::make_paint(color);
            self.pixmap.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                self.clip_mask.as_ref(),
            );
        }
        Ok(())
    }

    fn stroke_circle(
        &mut self,
        center: Point,
        radius: f32,
        color: Color,
        stroke: StrokeStyle,
    ) -> Result<()> {
        if color.a <= 0.0 || radius <= 0.0 || stroke.width <= 0.0 {
            return Ok(());
        }
        if let Some(path) =
            PathBuilder::from_circle(center.x * self.scale, center.y * self.scale, radius * self.scale)
        {
            let paint = Self::make_paint(color);
            let sk_stroke = Self::make_stroke(stroke, self.scale);
            self.pixmap.stroke_path(
                &path,
                &paint,
                &sk_stroke,
                Transform::identity(),
                self.clip_mask.as_ref(),
            );
        }
        Ok(())
    }

    fn draw_line(
        &mut self,
        from: Point,
        to: Point,
        color: Color,
        stroke: StrokeStyle,
    ) -> Result<()> {
        if color.a <= 0.0 || stroke.width <= 0.0 {
            return Ok(());
        }
        let mut pb = PathBuilder::new();
        pb.move_to(from.x * self.scale, from.y * self.scale);
        pb.line_to(to.x * self.scale, to.y * self.scale);
        if let Some(path) = pb.finish() {
            let paint = Self::make_paint(color);
            let sk_stroke = Self::make_stroke(stroke, self.scale);
            self.pixmap.stroke_path(
                &path,
                &paint,
                &sk_stroke,
                Transform::identity(),
                self.clip_mask.as_ref(),
            );
        }
        Ok(())
    }

    fn fill_path(&mut self, segments: &[PathSegment], color: Color) -> Result<()> {
        if color.a <= 0.0 {
            return Ok(());
        }
        if let Some(path) = Self::build_path(segments, self.scale) {
            let paint = Self::make_paint(color);
            self.pixmap.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                self.clip_mask.as_ref(),
            );
        }
        Ok(())
    }

    fn stroke_path(
        &mut self,
        segments: &[PathSegment],
        color: Color,
        stroke: StrokeStyle,
    ) -> Result<()> {
        if color.a <= 0.0 || stroke.width <= 0.0 {
            return Ok(());
        }
        if let Some(path) = Self::build_path(segments, self.scale) {
            let paint = Self::make_paint(color);
            let sk_stroke = Self::make_stroke(stroke, self.scale);
            self.pixmap.stroke_path(
                &path,
                &paint,
                &sk_stroke,
                Transform::identity(),
                self.clip_mask.as_ref(),
            );
        }
        Ok(())
    }

    fn draw_arc(
        &mut self,
        center: Point,
        radius: f32,
        start_deg: f32,
        sweep_deg: f32,
        color: Color,
        stroke: StrokeStyle,
    ) -> Result<()> {
        if color.a <= 0.0 || radius <= 0.0 || sweep_deg.abs() < 0.01 {
            return Ok(());
        }
        let steps = ((sweep_deg.abs() / 4.0).ceil() as usize).clamp(4, 180);
        let cx = center.x * self.scale;
        let cy = center.y * self.scale;
        let r = radius * self.scale;
        let mut pb = PathBuilder::new();
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let deg = start_deg + sweep_deg * t - 90.0;
            let rad = deg.to_radians();
            let px = cx + r * rad.cos();
            let py = cy + r * rad.sin();
            if i == 0 {
                pb.move_to(px, py);
            } else {
                pb.line_to(px, py);
            }
        }
        if let Some(path) = pb.finish() {
            let paint = Self::make_paint(color);
            let sk_stroke = Self::make_stroke(stroke, self.scale);
            self.pixmap.stroke_path(
                &path,
                &paint,
                &sk_stroke,
                Transform::identity(),
                self.clip_mask.as_ref(),
            );
        }
        Ok(())
    }

    fn draw_text(&mut self, _text: &str, _rect: Rect, _style: TextStyle, _color: Color) -> Result<()> {
        // Text rasterization will be wired to `cosmic-text` in the next step.
        Ok(())
    }

    fn measure_text(&self, text: &str, size: f32, weight: FontWeight) -> f32 {
        let factor = match weight {
            FontWeight::Bold => 0.56,
            FontWeight::SemiBold => 0.54,
            FontWeight::Medium => 0.52,
            FontWeight::Normal => 0.50,
        };
        text.chars().count() as f32 * size * factor
    }

    fn push_clip_rect(&mut self, rect: Rect) {
        self.clip_stack.push(rect);
        self.rebuild_clip_mask();
    }

    fn pop_clip_rect(&mut self) {
        self.clip_stack.pop();
        self.rebuild_clip_mask();
    }

    fn draw_image_fit(
        &mut self,
        frame: &DecodedFrame,
        rect: Rect,
        corner_radius: f32,
        opacity: f32,
    ) -> Result<()> {
        if frame.width == 0 || frame.height == 0 || opacity <= 0.0 || rect.w <= 0.0 || rect.h <= 0.0 {
            return Ok(());
        }
        // Convert premultiplied BGRA8 to premultiplied RGBA8 for tiny-skia
        let mut rgba = vec![0u8; frame.pixels_pbgra.len()];
        for (src, dst) in frame.pixels_pbgra.chunks_exact(4).zip(rgba.chunks_exact_mut(4)) {
            dst[0] = src[2];
            dst[1] = src[1];
            dst[2] = src[0];
            dst[3] = src[3];
        }
        let Some(src_pix) =
            tiny_skia::PixmapRef::from_bytes(&rgba, frame.width, frame.height)
        else {
            return Ok(());
        };

        let dst_x = rect.x * self.scale;
        let dst_y = rect.y * self.scale;
        let dst_w = rect.w * self.scale;
        let dst_h = rect.h * self.scale;

        let scale_x = dst_w / frame.width as f32;
        let scale_y = dst_h / frame.height as f32;
        let cover_scale = scale_x.max(scale_y);
        let draw_w = frame.width as f32 * cover_scale;
        let draw_h = frame.height as f32 * cover_scale;
        let off_x = dst_x + (dst_w - draw_w) * 0.5;
        let off_y = dst_y + (dst_h - draw_h) * 0.5;

        let transform = Transform::from_row(cover_scale, 0.0, 0.0, cover_scale, off_x, off_y);
        let paint = PixmapPaint {
            opacity: opacity.clamp(0.0, 1.0),
            blend_mode: tiny_skia::BlendMode::SourceOver,
            quality: tiny_skia::FilterQuality::Bilinear,
        };

        if corner_radius > 0.0 {
            if let Some(clip_path) = Self::rounded_rect_path(rect, corner_radius, self.scale) {
                if let Some(mut mask) = Mask::new(self.pixmap.width(), self.pixmap.height()) {
                    mask.fill_path(&clip_path, FillRule::Winding, true, Transform::identity());
                    self.pixmap.draw_pixmap(0, 0, src_pix, &paint, transform, Some(&mask));
                    return Ok(());
                }
            }
        }
        self.pixmap
            .draw_pixmap(0, 0, src_pix, &paint, transform, self.clip_mask.as_ref());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skia_canvas_renders_shapes_and_arc() {
        let mut canvas = SkiaCanvas::new(200.0, 120.0, 2.0).unwrap();
        assert_eq!(canvas.pixel_size(), (400, 240));
        canvas.clear(Color::rgba(18, 18, 22, 1.0));
        canvas
            .fill_rounded_rect(Rect::new(10.0, 10.0, 180.0, 100.0), 12.0, Color::from_hex("#60CDFF", 0.9))
            .unwrap();
        canvas
            .draw_arc(
                Point::new(100.0, 60.0),
                32.0,
                0.0,
                270.0,
                Color::WHITE,
                StrokeStyle::round(4.0),
            )
            .unwrap();
        assert!(canvas.as_rgba_bytes().iter().any(|&b| b > 20));
    }
}

use crate::canvas::{
    CanvasBackend, Color, FontWeight, PathSegment, Point, Rect, StrokeStyle, TextAlign, TextStyle,
};
use crate::DecodedFrame;
use anyhow::{anyhow, Result};
use cosmic_text::{
    Align, Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, Weight, Wrap,
};
use std::cell::RefCell;
use tiny_skia::{
    FillRule, LineCap, LineJoin, Mask, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Stroke,
    StrokeDash, Transform,
};

/// Cross-platform software 2D canvas powered by `tiny-skia` + `cosmic-text`.
/// Renders into a premultiplied RGBA8 framebuffer suitable for `softbuffer`, `wgpu`, Metal, or PNG export.
pub struct SkiaCanvas {
    pixmap: Pixmap,
    scale: f32,
    clip_stack: Vec<Rect>,
    clip_mask: Option<Mask>,
    font_system: RefCell<FontSystem>,
    swash_cache: RefCell<SwashCache>,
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
            font_system: RefCell::new(FontSystem::new()),
            swash_cache: RefCell::new(SwashCache::new()),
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

    fn effective_clip_bounds(&self) -> Option<Rect> {
        if self.clip_stack.is_empty() {
            return None;
        }
        let mut combined = self.clip_stack[0];
        for r in &self.clip_stack[1..] {
            let x0 = combined.x.max(r.x);
            let y0 = combined.y.max(r.y);
            let x1 = (combined.x + combined.w).min(r.x + r.w);
            let y1 = (combined.y + combined.h).min(r.y + r.h);
            combined = Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0));
        }
        Some(combined)
    }

    fn rebuild_clip_mask(&mut self) {
        let Some(combined) = self.effective_clip_bounds() else {
            self.clip_mask = None;
            return;
        };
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

    fn to_cosmic_weight(weight: FontWeight) -> Weight {
        match weight {
            FontWeight::Normal => Weight::NORMAL,
            FontWeight::Medium => Weight::MEDIUM,
            FontWeight::SemiBold => Weight::SEMIBOLD,
            FontWeight::Bold => Weight::BOLD,
        }
    }

    fn to_cosmic_align(align: TextAlign) -> Align {
        match align {
            TextAlign::Leading => Align::Left,
            TextAlign::Center => Align::Center,
            TextAlign::Trailing => Align::Right,
        }
    }

    #[inline]
    fn blend_pixel_premul(&mut self, px: i32, py: i32, r: u8, g: u8, b: u8, a: u8) {
        if a == 0 || px < 0 || py < 0 {
            return;
        }
        let ux = px as u32;
        let uy = py as u32;
        let w = self.pixmap.width();
        let h = self.pixmap.height();
        if ux >= w || uy >= h {
            return;
        }
        let idx = ((uy * w + ux) * 4) as usize;
        let data = self.pixmap.data_mut();
        let sa = a as u32;
        if sa == 255 {
            data[idx] = r;
            data[idx + 1] = g;
            data[idx + 2] = b;
            data[idx + 3] = 255;
            return;
        }
        let sr = (r as u32 * sa + 127) / 255;
        let sg = (g as u32 * sa + 127) / 255;
        let sb = (b as u32 * sa + 127) / 255;
        let inv_a = 255 - sa;
        data[idx] = (sr + (data[idx] as u32 * inv_a + 127) / 255).min(255) as u8;
        data[idx + 1] = (sg + (data[idx + 1] as u32 * inv_a + 127) / 255).min(255) as u8;
        data[idx + 2] = (sb + (data[idx + 2] as u32 * inv_a + 127) / 255).min(255) as u8;
        data[idx + 3] = (sa + (data[idx + 3] as u32 * inv_a + 127) / 255).min(255) as u8;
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

    fn draw_text(&mut self, text: &str, rect: Rect, style: TextStyle, color: Color) -> Result<()> {
        if text.is_empty() || color.a <= 0.0 || rect.w <= 1.0 || rect.h <= 1.0 {
            return Ok(());
        }
        let font_px = (style.size * self.scale).max(1.0);
        let line_h_px = (font_px * 1.24).max(font_px + 1.0);
        let rect_x_px = rect.x * self.scale;
        let rect_y_px = rect.y * self.scale;
        let rect_w_px = rect.w * self.scale;
        let rect_h_px = rect.h * self.scale;

        let clip_rect = if let Some(c) = self.effective_clip_bounds() {
            let x0 = rect.x.max(c.x);
            let y0 = rect.y.max(c.y);
            let x1 = (rect.x + rect.w).min(c.x + c.w);
            let y1 = (rect.y + rect.h).min(c.y + c.h);
            if x1 <= x0 || y1 <= y0 {
                return Ok(());
            }
            (
                (x0 * self.scale).floor() as i32,
                (y0 * self.scale).floor() as i32,
                (x1 * self.scale).ceil() as i32,
                (y1 * self.scale).ceil() as i32,
            )
        } else {
            (
                rect_x_px.floor() as i32,
                rect_y_px.floor() as i32,
                (rect_x_px + rect_w_px).ceil() as i32,
                (rect_y_px + rect_h_px).ceil() as i32,
            )
        };

        let mut font_sys = self.font_system.borrow_mut();
        let mut swash = self.swash_cache.borrow_mut();

        let mut buffer = Buffer::new(&mut font_sys, Metrics::new(font_px, line_h_px));
        buffer.set_wrap(
            &mut font_sys,
            if style.wrap { Wrap::WordOrGlyph } else { Wrap::None },
        );
        buffer.set_size(&mut font_sys, Some(rect_w_px), Some(rect_h_px));
        let attrs = Attrs::new()
            .family(Family::SansSerif)
            .weight(Self::to_cosmic_weight(style.weight));
        buffer.set_rich_text(
            &mut font_sys,
            [(text, attrs)],
            attrs,
            Shaping::Advanced,
        );
        for line in &mut buffer.lines {
            line.set_align(Some(Self::to_cosmic_align(style.align)));
        }
        buffer.shape_until_scroll(&mut font_sys, false);

        let run_count = buffer.layout_runs().count().max(1);
        let content_h_px = (run_count as f32) * line_h_px;
        let y_offset_px = rect_y_px + ((rect_h_px - content_h_px) * 0.5).max(0.0);

        let fg_r = (color.r.clamp(0.0, 1.0) * 255.0).round() as u8;
        let fg_g = (color.g.clamp(0.0, 1.0) * 255.0).round() as u8;
        let fg_b = (color.b.clamp(0.0, 1.0) * 255.0).round() as u8;
        let fg_a = color.a.clamp(0.0, 1.0);

        let mut pixels_to_draw: Vec<(i32, i32, u8, u8, u8, u8)> = Vec::new();
        let c_color = cosmic_text::Color::rgba(fg_r, fg_g, fg_b, (fg_a * 255.0).round() as u8);
        buffer.draw(
            &mut font_sys,
            &mut swash,
            c_color,
            |x, y, _w, _h, pix_color| {
                let px = rect_x_px.round() as i32 + x;
                let py = y_offset_px.round() as i32 + y;
                if px >= clip_rect.0
                    && px < clip_rect.2
                    && py >= clip_rect.1
                    && py < clip_rect.3
                    && pix_color.a() > 0
                {
                    pixels_to_draw.push((
                        px,
                        py,
                        pix_color.r(),
                        pix_color.g(),
                        pix_color.b(),
                        pix_color.a(),
                    ));
                }
            },
        );
        drop(swash);
        drop(font_sys);

        for (px, py, r, g, b, a) in pixels_to_draw {
            self.blend_pixel_premul(px, py, r, g, b, a);
        }
        Ok(())
    }

    fn measure_text(&self, text: &str, size: f32, weight: FontWeight) -> f32 {
        if text.is_empty() || size <= 0.0 {
            return 0.0;
        }
        let mut font_sys = self.font_system.borrow_mut();
        let mut buffer = Buffer::new(&mut font_sys, Metrics::new(size, size * 1.24));
        buffer.set_wrap(&mut font_sys, Wrap::None);
        buffer.set_size(&mut font_sys, Some(4096.0), Some(size * 2.0));
        let attrs = Attrs::new()
            .family(Family::SansSerif)
            .weight(Self::to_cosmic_weight(weight));
        buffer.set_text(&mut font_sys, text, attrs, Shaping::Advanced);
        buffer.shape_until_scroll(&mut font_sys, false);

        let max_w = buffer
            .layout_runs()
            .map(|r| r.line_w)
            .fold(0.0f32, f32::max);
        if max_w > 0.0 {
            max_w
        } else {
            text.chars().count() as f32 * size * 0.52
        }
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
            .fill_rounded_rect(
                Rect::new(10.0, 10.0, 180.0, 100.0),
                12.0,
                Color::from_hex("#60CDFF", 0.9),
            )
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

    #[test]
    fn skia_canvas_measures_and_renders_text() {
        let mut canvas = SkiaCanvas::new(240.0, 60.0, 1.0).unwrap();
        canvas.clear(Color::BLACK);
        let w_short = canvas.measure_text("25:00", 18.0, FontWeight::Bold);
        let w_long = canvas.measure_text("25:00 Focus Session", 18.0, FontWeight::Bold);
        assert!(w_short > 0.0);
        assert!(w_long > w_short);

        canvas
            .draw_text(
                "FocusGrow",
                Rect::new(10.0, 10.0, 220.0, 40.0),
                TextStyle::new(18.0, FontWeight::Bold, TextAlign::Center),
                Color::WHITE,
            )
            .unwrap();
        assert!(canvas.as_rgba_bytes().iter().any(|&b| b > 10));
    }
}

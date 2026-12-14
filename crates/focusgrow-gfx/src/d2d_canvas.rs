use crate::canvas::{
    CanvasBackend, Color, FontWeight, PathSegment, Point, Rect, StrokeStyle, TextAlign, TextStyle,
};
use crate::dcomp::{create_text_format, create_text_format_single_line};
use crate::DecodedFrame;
use anyhow::Result;
use windows::core::Interface;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_PIXEL_FORMAT,
    D2D_RECT_F, D2D_SIZE_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1Factory1, ID2D1PathGeometry1, ID2D1StrokeStyle,
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL,
    D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_PROPERTIES1, D2D1_CAP_STYLE_FLAT, D2D1_CAP_STYLE_ROUND,
    D2D1_DASH_STYLE_CUSTOM, D2D1_DASH_STYLE_SOLID, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE,
    D2D1_INTERPOLATION_MODE_LINEAR, D2D1_LAYER_PARAMETERS1, D2D1_ROUNDED_RECT,
    D2D1_STROKE_STYLE_PROPERTIES1, D2D1_SWEEP_DIRECTION_CLOCKWISE,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows_numerics::{Matrix3x2, Vector2};

/// Direct2D + DirectWrite implementation of `CanvasBackend` for hardware-accelerated Windows rendering.
pub struct D2DCanvas<'a> {
    pub dc: &'a ID2D1DeviceContext,
    pub factory: &'a ID2D1Factory1,
    pub dwrite: &'a IDWriteFactory,
    width: f32,
    height: f32,
}

impl<'a> D2DCanvas<'a> {
    pub fn new(
        dc: &'a ID2D1DeviceContext,
        factory: &'a ID2D1Factory1,
        dwrite: &'a IDWriteFactory,
        width: f32,
        height: f32,
    ) -> Self {
        Self {
            dc,
            factory,
            dwrite,
            width,
            height,
        }
    }

    fn to_d2d_color(c: Color) -> D2D1_COLOR_F {
        D2D1_COLOR_F {
            r: c.r,
            g: c.g,
            b: c.b,
            a: c.a,
        }
    }

    fn to_d2d_rect(r: Rect) -> D2D_RECT_F {
        D2D_RECT_F {
            left: r.x,
            top: r.y,
            right: r.x + r.w,
            bottom: r.y + r.h,
        }
    }

    fn to_vec2(p: Point) -> Vector2 {
        Vector2 { X: p.x, Y: p.y }
    }

    fn to_dwrite_weight(w: FontWeight) -> DWRITE_FONT_WEIGHT {
        match w {
            FontWeight::Normal => DWRITE_FONT_WEIGHT_NORMAL,
            FontWeight::Medium => DWRITE_FONT_WEIGHT_MEDIUM,
            FontWeight::SemiBold => DWRITE_FONT_WEIGHT_SEMI_BOLD,
            FontWeight::Bold => DWRITE_FONT_WEIGHT_BOLD,
        }
    }

    fn to_dwrite_align(a: TextAlign) -> DWRITE_TEXT_ALIGNMENT {
        match a {
            TextAlign::Leading => DWRITE_TEXT_ALIGNMENT_LEADING,
            TextAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
            TextAlign::Trailing => DWRITE_TEXT_ALIGNMENT_TRAILING,
        }
    }

    fn make_stroke_style(&self, stroke: StrokeStyle) -> Result<Option<ID2D1StrokeStyle>> {
        if !stroke.round_cap && stroke.dash.is_none() {
            return Ok(None);
        }
        let cap = if stroke.round_cap {
            D2D1_CAP_STYLE_ROUND
        } else {
            D2D1_CAP_STYLE_FLAT
        };
        let dash_style = if stroke.dash.is_some() {
            D2D1_DASH_STYLE_CUSTOM
        } else {
            D2D1_DASH_STYLE_SOLID
        };
        let props = D2D1_STROKE_STYLE_PROPERTIES1 {
            startCap: cap,
            endCap: cap,
            dashCap: cap,
            dashStyle: dash_style,
            ..Default::default()
        };
        let dashes = stroke.dash.map(|(on, off)| [on, off]);
        let style1 = unsafe {
            self.factory
                .CreateStrokeStyle(&props, dashes.as_ref().map(|d| d.as_slice()))
        }?;
        let base: ID2D1StrokeStyle = style1.cast()?;
        Ok(Some(base))
    }

    fn build_geometry(&self, segments: &[PathSegment], filled: bool) -> Result<ID2D1PathGeometry1> {
        let geom = unsafe { self.factory.CreatePathGeometry() }?;
        let sink = unsafe { geom.Open() }?;
        let mut figure_open = false;
        let begin_mode = if filled {
            D2D1_FIGURE_BEGIN_FILLED
        } else {
            D2D1_FIGURE_BEGIN_HOLLOW
        };

        for seg in segments {
            match *seg {
                PathSegment::MoveTo(p) => {
                    if figure_open {
                        unsafe { sink.EndFigure(D2D1_FIGURE_END_OPEN) };
                    }
                    unsafe { sink.BeginFigure(Self::to_vec2(p), begin_mode) };
                    figure_open = true;
                }
                PathSegment::LineTo(p) => {
                    if figure_open {
                        unsafe { sink.AddLine(Self::to_vec2(p)) };
                    }
                }
                PathSegment::QuadTo { ctrl, to } => {
                    if figure_open {
                        let c1 = Point::new(
                            ctrl.x + (ctrl.x - to.x) * (1.0 / 3.0),
                            ctrl.y + (ctrl.y - to.y) * (1.0 / 3.0),
                        );
                        unsafe {
                            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                                point1: Self::to_vec2(c1),
                                point2: Self::to_vec2(ctrl),
                                point3: Self::to_vec2(to),
                            });
                        }
                    }
                }
                PathSegment::CubicTo { c1, c2, to } => {
                    if figure_open {
                        unsafe {
                            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                                point1: Self::to_vec2(c1),
                                point2: Self::to_vec2(c2),
                                point3: Self::to_vec2(to),
                            });
                        }
                    }
                }
                PathSegment::Close => {
                    if figure_open {
                        unsafe { sink.EndFigure(D2D1_FIGURE_END_CLOSED) };
                        figure_open = false;
                    }
                }
            }
        }
        if figure_open {
            unsafe { sink.EndFigure(D2D1_FIGURE_END_OPEN) };
        }
        unsafe { sink.Close() }?;
        Ok(geom)
    }
}

impl CanvasBackend for D2DCanvas<'_> {
    fn size(&self) -> (f32, f32) {
        (self.width, self.height)
    }

    fn clear(&mut self, color: Color) {
        unsafe { self.dc.Clear(Some(&Self::to_d2d_color(color))) };
    }

    fn fill_rounded_rect(&mut self, rect: Rect, radius: f32, color: Color) -> Result<()> {
        if color.a <= 0.0 {
            return Ok(());
        }
        let brush = unsafe { self.dc.CreateSolidColorBrush(&Self::to_d2d_color(color), None) }?;
        let rr = D2D1_ROUNDED_RECT {
            rect: Self::to_d2d_rect(rect),
            radiusX: radius,
            radiusY: radius,
        };
        unsafe { self.dc.FillRoundedRectangle(&rr, &brush) };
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
        let brush = unsafe { self.dc.CreateSolidColorBrush(&Self::to_d2d_color(color), None) }?;
        let style = self.make_stroke_style(stroke)?;
        let rr = D2D1_ROUNDED_RECT {
            rect: Self::to_d2d_rect(rect),
            radiusX: radius,
            radiusY: radius,
        };
        unsafe {
            self.dc
                .DrawRoundedRectangle(&rr, &brush, stroke.width, style.as_ref());
        }
        Ok(())
    }

    fn fill_circle(&mut self, center: Point, radius: f32, color: Color) -> Result<()> {
        if color.a <= 0.0 || radius <= 0.0 {
            return Ok(());
        }
        let brush = unsafe { self.dc.CreateSolidColorBrush(&Self::to_d2d_color(color), None) }?;
        let ellipse = D2D1_ELLIPSE {
            point: Self::to_vec2(center),
            radiusX: radius,
            radiusY: radius,
        };
        unsafe { self.dc.FillEllipse(&ellipse, &brush) };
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
        let brush = unsafe { self.dc.CreateSolidColorBrush(&Self::to_d2d_color(color), None) }?;
        let style = self.make_stroke_style(stroke)?;
        let ellipse = D2D1_ELLIPSE {
            point: Self::to_vec2(center),
            radiusX: radius,
            radiusY: radius,
        };
        unsafe {
            self.dc
                .DrawEllipse(&ellipse, &brush, stroke.width, style.as_ref());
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
        let brush = unsafe { self.dc.CreateSolidColorBrush(&Self::to_d2d_color(color), None) }?;
        let style = self.make_stroke_style(stroke)?;
        unsafe {
            self.dc.DrawLine(
                Self::to_vec2(from),
                Self::to_vec2(to),
                &brush,
                stroke.width,
                style.as_ref(),
            );
        }
        Ok(())
    }

    fn fill_path(&mut self, segments: &[PathSegment], color: Color) -> Result<()> {
        if color.a <= 0.0 {
            return Ok(());
        }
        let geom = self.build_geometry(segments, true)?;
        let brush = unsafe { self.dc.CreateSolidColorBrush(&Self::to_d2d_color(color), None) }?;
        unsafe { self.dc.FillGeometry(&geom, &brush, None) };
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
        let geom = self.build_geometry(segments, false)?;
        let brush = unsafe { self.dc.CreateSolidColorBrush(&Self::to_d2d_color(color), None) }?;
        let style = self.make_stroke_style(stroke)?;
        unsafe {
            self.dc
                .DrawGeometry(&geom, &brush, stroke.width, style.as_ref());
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
        let clamped_sweep = sweep_deg.clamp(-359.9, 359.9);
        let a0 = (start_deg - 90.0).to_radians();
        let a1 = (start_deg + clamped_sweep - 90.0).to_radians();
        let p0 = Point::new(center.x + radius * a0.cos(), center.y + radius * a0.sin());
        let p1 = Point::new(center.x + radius * a1.cos(), center.y + radius * a1.sin());

        let geom = unsafe { self.factory.CreatePathGeometry() }?;
        let sink = unsafe { geom.Open() }?;
        unsafe {
            sink.BeginFigure(Self::to_vec2(p0), D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: Self::to_vec2(p1),
                size: D2D_SIZE_F {
                    width: radius,
                    height: radius,
                },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: if clamped_sweep.abs() > 180.0 {
                    D2D1_ARC_SIZE_LARGE
                } else {
                    D2D1_ARC_SIZE_SMALL
                },
            });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close()?;
        }

        let brush = unsafe { self.dc.CreateSolidColorBrush(&Self::to_d2d_color(color), None) }?;
        let style = self.make_stroke_style(stroke)?;
        unsafe {
            self.dc
                .DrawGeometry(&geom, &brush, stroke.width, style.as_ref());
        }
        Ok(())
    }

    fn draw_text(&mut self, text: &str, rect: Rect, style: TextStyle, color: Color) -> Result<()> {
        let weight = Self::to_dwrite_weight(style.weight);
        let align = Self::to_dwrite_align(style.align);
        let fmt = if style.wrap {
            create_text_format(
                self.dwrite,
                "Segoe UI",
                style.size,
                weight,
                align,
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
            )?
        } else {
            create_text_format_single_line(
                self.dwrite,
                "Segoe UI",
                style.size,
                weight,
                align,
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
            )?
        };
        let brush = unsafe { self.dc.CreateSolidColorBrush(&Self::to_d2d_color(color), None) }?;
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            self.dc.DrawText(
                &wide,
                &fmt,
                &Self::to_d2d_rect(rect),
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
        Ok(())
    }

    fn measure_text(&self, text: &str, size: f32, weight: FontWeight) -> f32 {
        let Ok(fmt) = create_text_format_single_line(
            self.dwrite,
            "Segoe UI",
            size,
            Self::to_dwrite_weight(weight),
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        ) else {
            return text.chars().count() as f32 * size * 0.52;
        };
        let wide: Vec<u16> = text.encode_utf16().collect();
        let Ok(tl) = (unsafe { self.dwrite.CreateTextLayout(&wide, &fmt, 4096.0, 64.0) }) else {
            return text.chars().count() as f32 * size * 0.52;
        };
        let mut metrics = DWRITE_TEXT_METRICS::default();
        if unsafe { tl.GetMetrics(&mut metrics) }.is_ok() {
            metrics.widthIncludingTrailingWhitespace.max(metrics.width)
        } else {
            text.chars().count() as f32 * size * 0.52
        }
    }

    fn push_clip_rect(&mut self, rect: Rect) {
        unsafe {
            self.dc
                .PushAxisAlignedClip(&Self::to_d2d_rect(rect), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
    }

    fn pop_clip_rect(&mut self) {
        unsafe { self.dc.PopAxisAlignedClip() };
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
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
            colorContext: Default::default(),
        };
        let bmp = unsafe {
            self.dc.CreateBitmap(
                D2D_SIZE_U {
                    width: frame.width,
                    height: frame.height,
                },
                Some(frame.pixels_pbgra.as_ptr() as *const _),
                frame.width * 4,
                &props,
            )
        }?;

        let scale_x = rect.w / frame.width as f32;
        let scale_y = rect.h / frame.height as f32;
        let cover_scale = scale_x.max(scale_y);
        let draw_w = frame.width as f32 * cover_scale;
        let draw_h = frame.height as f32 * cover_scale;
        let dst = D2D_RECT_F {
            left: rect.x + (rect.w - draw_w) * 0.5,
            top: rect.y + (rect.h - draw_h) * 0.5,
            right: rect.x + (rect.w + draw_w) * 0.5,
            bottom: rect.y + (rect.h + draw_h) * 0.5,
        };

        let clip_geom = if corner_radius > 0.0 {
            let rr = D2D1_ROUNDED_RECT {
                rect: Self::to_d2d_rect(rect),
                radiusX: corner_radius,
                radiusY: corner_radius,
            };
            unsafe { self.factory.CreateRoundedRectangleGeometry(&rr) }.ok()
        } else {
            None
        };

        if let Some(ref geom) = clip_geom {
            let layer_params = D2D1_LAYER_PARAMETERS1 {
                contentBounds: Self::to_d2d_rect(rect),
                geometricMask: std::mem::ManuallyDrop::new(Some(geom.clone().into())),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: 1.0,
                ..Default::default()
            };
            unsafe { self.dc.PushLayer(&layer_params, None) };
            unsafe {
                self.dc.DrawBitmap(
                    &bmp,
                    Some(&dst),
                    opacity,
                    D2D1_INTERPOLATION_MODE_LINEAR,
                    None,
                    None,
                );
            }
            unsafe { self.dc.PopLayer() };
        } else {
            unsafe {
                self.dc.PushAxisAlignedClip(
                    &Self::to_d2d_rect(rect),
                    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                );
                self.dc.DrawBitmap(
                    &bmp,
                    Some(&dst),
                    opacity,
                    D2D1_INTERPOLATION_MODE_LINEAR,
                    None,
                    None,
                );
                self.dc.PopAxisAlignedClip();
            }
        }
        Ok(())
    }
}

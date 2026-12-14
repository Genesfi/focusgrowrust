use anyhow::{bail, Context, Result};
use image::codecs::gif::GifDecoder;
use image::codecs::webp::WebPDecoder;
use image::{AnimationDecoder, ImageFormat, ImageReader};
use std::io::Cursor;
use std::path::Path;

#[cfg(windows)]
use windows::core::Interface;
#[cfg(windows)]
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_SIZE_U,
};
#[cfg(windows)]
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap1, ID2D1DeviceContext, D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_PROPERTIES1,
};
#[cfg(windows)]
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
#[cfg(windows)]
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmapSource, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom,
};
#[cfg(windows)]
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::HICON;

const DEFAULT_FRAME_DELAY_MS: u32 = 100;
const MAX_DIMENSION_PX: u32 = 360;

/// One composited animation frame in premultiplied BGRA8 format.
#[derive(Clone)]
pub struct DecodedFrame {
    pub width: u32,
    pub height: u32,
    pub delay_ms: u32,
    pub pixels_pbgra: Vec<u8>,
}

/// Decoded image or animated GIF/WebP ready to upload to GPU textures.
pub struct DecodedAnimation {
    pub width: u32,
    pub height: u32,
    pub frames: Vec<DecodedFrame>,
}

/// GPU-resident animated bitmap sequence backed by `ID2D1Bitmap1`.
#[cfg(windows)]
pub struct GpuAnimation {
    pub width: u32,
    pub height: u32,
    pub frames: Vec<GpuFrame>,
}

#[cfg(windows)]
pub struct GpuFrame {
    pub delay_ms: u32,
    pub bitmap: ID2D1Bitmap1,
}

#[cfg(windows)]
impl GpuAnimation {
    fn upload_frames(dc: &ID2D1DeviceContext, decoded: &DecodedAnimation) -> Result<Vec<GpuFrame>> {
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

        let mut gpu_frames = Vec::with_capacity(decoded.frames.len());
        for frame in &decoded.frames {
            let size = D2D_SIZE_U {
                width: frame.width,
                height: frame.height,
            };
            let pitch = frame.width * 4;
            let bmp = unsafe {
                dc.CreateBitmap(
                    size,
                    Some(frame.pixels_pbgra.as_ptr() as *const _),
                    pitch,
                    &props,
                )
            }
            .context("failed to upload decoded frame to ID2D1Bitmap1")?;

            gpu_frames.push(GpuFrame {
                delay_ms: frame.delay_ms,
                bitmap: bmp,
            });
        }
        Ok(gpu_frames)
    }

    pub fn from_decoded(dc: &ID2D1DeviceContext, decoded: &DecodedAnimation) -> Result<Self> {
        let frames = Self::upload_frames(dc, decoded)?;
        Ok(Self {
            width: decoded.width,
            height: decoded.height,
            frames,
        })
    }

    /// Appends additional decoded frames onto an already-uploaded first-frame preview.
    pub fn append_decoded(&mut self, dc: &ID2D1DeviceContext, tail: &DecodedAnimation) -> Result<()> {
        let mut more = Self::upload_frames(dc, tail)?;
        self.frames.append(&mut more);
        Ok(())
    }

    pub fn is_animated(&self) -> bool {
        self.frames.len() > 1
    }
}

/// Decodes a local `.gif`, `.webp`, `.png`, or `.jpg` into premultiplied BGRA frames.
pub fn decode_image_file(path: &Path) -> Result<DecodedAnimation> {
    decode_image_file_progressive(path, None::<fn(DecodedAnimation)>)
}

/// Decodes a local image file, optionally emitting Frame 0 immediately for multi-frame animations
/// before decoding the remaining frames (`tail` contains frames `1..N` when callback fires).
pub fn decode_image_file_progressive<F>(
    path: &Path,
    on_first_frame: Option<F>,
) -> Result<DecodedAnimation>
where
    F: FnMut(DecodedAnimation),
{
    let bytes = std::fs::read(path)
        .with_context(|| format!("failed to read image file {}", path.display()))?;
    decode_bytes_with_hook(&bytes, &path.display().to_string(), on_first_frame)
}

/// Decodes in-memory image bytes (`.gif`, `.webp`, `.png`, `.jpg`) into premultiplied BGRA frames.
pub fn decode_image_bytes(bytes: &[u8]) -> Result<DecodedAnimation> {
    decode_bytes_with_hook(bytes, "<memory>", None::<fn(DecodedAnimation)>)
}

fn decode_bytes_with_hook<F>(
    bytes: &[u8],
    label: &str,
    on_first_frame: Option<F>,
) -> Result<DecodedAnimation>
where
    F: FnMut(DecodedAnimation),
{
    if bytes.is_empty() {
        bail!("image byte buffer is empty: {label}");
    }

    let format = image::guess_format(bytes).ok();
    match format {
        Some(ImageFormat::Gif) => {
            let decoder = GifDecoder::new(Cursor::new(bytes))
                .with_context(|| format!("failed to initialize GIF decoder for {label}"))?;
            return decode_animated_frames(decoder.into_frames(), label, on_first_frame);
        }
        Some(ImageFormat::WebP) => {
            if let Ok(decoder) = WebPDecoder::new(Cursor::new(bytes)) {
                if decoder.has_animation() {
                    return decode_animated_frames(decoder.into_frames(), label, on_first_frame);
                }
            }
        }
        _ => {}
    }

    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .with_context(|| format!("failed to detect image format for {label}"))?;
    let dyn_img = reader
        .decode()
        .with_context(|| format!("failed to decode image {label}"))?;
    let rgba_img = dyn_img.to_rgba8();
    let (raw_w, raw_h) = rgba_img.dimensions();
    if raw_w == 0 || raw_h == 0 {
        bail!("invalid image dimensions {raw_w}x{raw_h}: {label}");
    }
    let raw_pbgra = rgba_to_pbgra(rgba_img.as_raw());
    let (w, h, pixels) = downscale_if_needed(raw_w, raw_h, &raw_pbgra, MAX_DIMENSION_PX);
    Ok(DecodedAnimation {
        width: w,
        height: h,
        frames: vec![DecodedFrame {
            width: w,
            height: h,
            delay_ms: DEFAULT_FRAME_DELAY_MS,
            pixels_pbgra: pixels,
        }],
    })
}

fn decode_animated_frames<F>(
    frames_iter: image::Frames<'_>,
    label: &str,
    mut on_first_frame: Option<F>,
) -> Result<DecodedAnimation>
where
    F: FnMut(DecodedAnimation),
{
    let mut plan: Option<DownscalePlan> = None;
    let mut out_w = 0u32;
    let mut out_h = 0u32;
    let mut frames = Vec::new();
    let mut seen_any = false;

    for (idx, frame_res) in frames_iter.enumerate() {
        let frame = frame_res
            .with_context(|| format!("failed to decode animation frame {idx} for {label}"))?;
        let (numer, denom) = frame.delay().numer_denom_ms();
        let ms = if denom == 0 {
            DEFAULT_FRAME_DELAY_MS
        } else {
            numer / denom
        };
        let delay_ms = if ms < 20 { DEFAULT_FRAME_DELAY_MS } else { ms };

        let buf = frame.into_buffer();
        let (fw, fh) = buf.dimensions();
        if fw == 0 || fh == 0 {
            continue;
        }
        let pbgra = rgba_to_pbgra(buf.as_raw());
        let active_plan = plan.get_or_insert_with(|| DownscalePlan::new(fw, fh, MAX_DIMENSION_PX));
        out_w = active_plan.nw;
        out_h = active_plan.nh;

        let scaled = if fw == active_plan.w && fh == active_plan.h {
            active_plan.apply(&pbgra)
        } else {
            downscale_if_needed(fw, fh, &pbgra, MAX_DIMENSION_PX).2
        };

        let decoded_frame = DecodedFrame {
            width: out_w,
            height: out_h,
            delay_ms,
            pixels_pbgra: scaled,
        };

        if !seen_any {
            seen_any = true;
            if let Some(ref mut cb) = on_first_frame {
                cb(DecodedAnimation {
                    width: out_w,
                    height: out_h,
                    frames: vec![decoded_frame],
                });
            } else {
                frames.push(decoded_frame);
            }
        } else {
            frames.push(decoded_frame);
        }
    }

    if !seen_any {
        bail!("image contains zero frames: {label}");
    }

    Ok(DecodedAnimation {
        width: out_w,
        height: out_h,
        frames,
    })
}

/// Converts straight RGBA8 pixels to premultiplied BGRA8 (compatible with Direct2D & Metal/CoreGraphics).
fn rgba_to_pbgra(rgba: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; rgba.len()];
    for (src, dst) in rgba.chunks_exact(4).zip(out.chunks_exact_mut(4)) {
        let a = src[3] as u32;
        if a == 255 {
            dst[0] = src[2];
            dst[1] = src[1];
            dst[2] = src[0];
            dst[3] = 255;
        } else if a == 0 {
            dst.fill(0);
        } else {
            dst[0] = ((src[2] as u32 * a + 127) / 255) as u8;
            dst[1] = ((src[1] as u32 * a + 127) / 255) as u8;
            dst[2] = ((src[0] as u32 * a + 127) / 255) as u8;
            dst[3] = a as u8;
        }
    }
    out
}

/// Decodes a Win32 `HICON` handle directly into premultiplied BGRA8 via WIC.
#[cfg(windows)]
pub fn decode_hicon_to_frame(hicon_raw: isize) -> Result<DecodedFrame> {
    if hicon_raw == 0 {
        bail!("null HICON");
    }
    let factory: IWICImagingFactory =
        unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
            .context("failed to create WIC imaging factory for HICON")?;
    let wic_bmp = unsafe { factory.CreateBitmapFromHICON(HICON(hicon_raw as *mut _)) }
        .context("CreateBitmapFromHICON failed")?;
    let source: IWICBitmapSource = wic_bmp.cast()?;
    let (width, height, pixels_pbgra) = convert_source_to_pbgra(&factory, &source)?;
    Ok(DecodedFrame {
        width,
        height,
        delay_ms: 0,
        pixels_pbgra,
    })
}

#[cfg(windows)]
fn convert_source_to_pbgra(
    factory: &IWICImagingFactory,
    source: &IWICBitmapSource,
) -> Result<(u32, u32, Vec<u8>)> {
    let mut width = 0u32;
    let mut height = 0u32;
    unsafe { source.GetSize(&mut width, &mut height) }?;

    let converter = unsafe { factory.CreateFormatConverter() }?;
    unsafe {
        converter.Initialize(
            source,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
    }

    let stride = width.checked_mul(4).context("stride overflow")?;
    let buf_len = (stride as usize)
        .checked_mul(height as usize)
        .context("pixel buffer overflow")?;
    let mut buffer = vec![0u8; buf_len];
    unsafe { converter.CopyPixels(std::ptr::null(), stride, &mut buffer) }?;

    Ok((width, height, buffer))
}

struct DownscalePlan {
    w: u32,
    h: u32,
    nw: u32,
    nh: u32,
    bypass: bool,
    x_map: Vec<(usize, usize, u32, u32)>,
    y_map: Vec<(usize, usize, u32, u32)>,
}

impl DownscalePlan {
    fn new(w: u32, h: u32, max_dim: u32) -> Self {
        if w <= max_dim && h <= max_dim {
            return Self {
                w,
                h,
                nw: w,
                nh: h,
                bypass: true,
                x_map: Vec::new(),
                y_map: Vec::new(),
            };
        }
        let scale = (max_dim as f32 / w.max(h) as f32).min(1.0);
        let nw = ((w as f32 * scale).round() as u32).max(1);
        let nh = ((h as f32 * scale).round() as u32).max(1);

        let build_axis = |src_len: u32, dst_len: u32, stride: usize| -> Vec<(usize, usize, u32, u32)> {
            (0..dst_len)
                .map(|n| {
                    let s = ((n as f32 + 0.5) * src_len as f32 / dst_len as f32 - 0.5)
                        .clamp(0.0, (src_len - 1) as f32);
                    let p0 = s.floor() as u32;
                    let p1 = (p0 + 1).min(src_len - 1);
                    let f = ((s - p0 as f32) * 256.0).round() as u32;
                    let w1 = f.min(256);
                    let w0 = 256 - w1;
                    (p0 as usize * stride, p1 as usize * stride, w0, w1)
                })
                .collect()
        };

        let x_map = build_axis(w, nw, 4);
        let y_map = build_axis(h, nh, (w * 4) as usize);
        Self {
            w,
            h,
            nw,
            nh,
            bypass: false,
            x_map,
            y_map,
        }
    }

    fn apply(&self, src: &[u8]) -> Vec<u8> {
        if self.bypass {
            return src.to_vec();
        }
        let _ = (self.w, self.h);
        let mut out = vec![0u8; (self.nw * self.nh * 4) as usize];
        let mut di = 0usize;
        for &(row0, row1, wy0, wy1) in &self.y_map {
            for &(col0, col1, wx0, wx1) in &self.x_map {
                let i00 = row0 + col0;
                let i10 = row0 + col1;
                let i01 = row1 + col0;
                let i11 = row1 + col1;

                let w00 = wx0 * wy0;
                let w10 = wx1 * wy0;
                let w01 = wx0 * wy1;
                let w11 = wx1 * wy1;

                for c in 0..4 {
                    let v = src[i00 + c] as u32 * w00
                        + src[i10 + c] as u32 * w10
                        + src[i01 + c] as u32 * w01
                        + src[i11 + c] as u32 * w11;
                    out[di + c] = ((v + 32768) >> 16).min(255) as u8;
                }
                di += 4;
            }
        }
        out
    }
}

fn downscale_if_needed(w: u32, h: u32, src: &[u8], max_dim: u32) -> (u32, u32, Vec<u8>) {
    let plan = DownscalePlan::new(w, h, max_dim);
    (plan.nw, plan.nh, plan.apply(src))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn minimal_two_frame_gif_bytes() -> &'static [u8] {
        #[rustfmt::skip]
        const GIF_BYTES: &[u8] = &[
            b'G', b'I', b'F', b'8', b'9', b'a',
            0x01, 0x00, 0x01, 0x00, 0x80, 0x00, 0x00, // 1x1, 2-color GCT
            0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF,       // Red, Blue
            0x21, 0xFF, 0x0B, b'N', b'E', b'T', b'S', b'C', b'A', b'P', b'E', b'2', b'.', b'0',
            0x03, 0x01, 0x00, 0x00, 0x00,             // Loop forever
            // Frame 1: delay 10 (100ms)
            0x21, 0xF9, 0x04, 0x04, 0x0A, 0x00, 0x00, 0x00,
            0x2C, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00,
            0x02, 0x02, 0x44, 0x01, 0x00,
            // Frame 2: delay 20 (200ms)
            0x21, 0xF9, 0x04, 0x04, 0x14, 0x00, 0x00, 0x00,
            0x2C, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00,
            0x02, 0x02, 0x4C, 0x01, 0x00,
            0x3B, // Trailer
        ];
        GIF_BYTES
    }

    #[test]
    fn decodes_minimal_two_frame_gif_with_delays() {
        let tmp = std::env::temp_dir().join("focusgrow_gfx_test_2frame.gif");
        fs::write(&tmp, minimal_two_frame_gif_bytes()).unwrap();

        let decoded = decode_image_file(&tmp).expect("decode 2-frame gif");
        let _ = fs::remove_file(&tmp);

        assert_eq!(decoded.width, 1);
        assert_eq!(decoded.height, 1);
        assert_eq!(decoded.frames.len(), 2);
        assert_eq!(decoded.frames[0].delay_ms, 100);
        assert_eq!(decoded.frames[1].delay_ms, 200);
    }

    #[test]
    fn decodes_two_frame_gif_from_memory_bytes() {
        let decoded = decode_image_bytes(minimal_two_frame_gif_bytes()).expect("decode gif bytes");

        assert_eq!(decoded.width, 1);
        assert_eq!(decoded.height, 1);
        assert_eq!(decoded.frames.len(), 2);
        assert_eq!(decoded.frames[0].delay_ms, 100);
        assert_eq!(decoded.frames[1].delay_ms, 200);
    }

    #[test]
    fn progressive_gif_emits_frame_zero_then_tail() {
        let tmp = std::env::temp_dir().join("focusgrow_gfx_test_prog.gif");
        fs::write(&tmp, minimal_two_frame_gif_bytes()).unwrap();

        let mut first_count = 0usize;
        let tail = decode_image_file_progressive(
            &tmp,
            Some(|first: DecodedAnimation| {
                first_count = first.frames.len();
                assert_eq!(first.frames[0].delay_ms, 100);
            }),
        )
        .expect("progressive decode");
        let _ = fs::remove_file(&tmp);

        assert_eq!(first_count, 1);
        assert_eq!(tail.frames.len(), 1);
        assert_eq!(tail.frames[0].delay_ms, 200);
    }

    #[test]
    fn downscale_preserves_dimensions_when_under_cap() {
        let px = vec![255u8; 4 * 4 * 4];
        let (w, h, out) = downscale_if_needed(4, 4, &px, 720);
        assert_eq!((w, h), (4, 4));
        assert_eq!(out.len(), px.len());
    }
}

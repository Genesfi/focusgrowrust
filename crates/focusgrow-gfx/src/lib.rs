pub mod canvas;
pub mod color_extract;
#[cfg(windows)]
pub mod d2d_canvas;
#[cfg(windows)]
pub mod dcomp;
pub mod gif_decoder;
pub mod skia_canvas;
#[cfg(windows)]
pub mod vinyl_renderer;

pub use canvas::{
    CanvasBackend, Color, FontWeight, PathSegment, Point, Rect, StrokeStyle, TextAlign, TextStyle,
};
pub use color_extract::extract_album_accent;
#[cfg(windows)]
pub use d2d_canvas::D2DCanvas;
#[cfg(windows)]
pub use dcomp::DCompSurface;
pub use gif_decoder::{
    decode_image_bytes, decode_image_file, decode_image_file_progressive, DecodedAnimation,
    DecodedFrame,
};
#[cfg(windows)]
pub use gif_decoder::{decode_hicon_to_frame, GpuAnimation};
pub use skia_canvas::SkiaCanvas;
#[cfg(windows)]
pub use vinyl_renderer::{draw_vinyl_disc, upload_frame_bitmap};

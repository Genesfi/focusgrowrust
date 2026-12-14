use anyhow::Result;
use std::path::PathBuf;

/// Opens a native OS file picker for GIF / WebP / PNG / JPEG files.
pub fn pick_image_file() -> Result<Option<PathBuf>> {
    let picked = rfd::FileDialog::new()
        .set_title("Select Custom GIF / Background Image - FocusGrow")
        .add_filter(
            "Animated GIF & Images (*.gif;*.webp;*.png;*.jpg)",
            &["gif", "webp", "png", "jpg", "jpeg"],
        )
        .add_filter("GIF Files (*.gif)", &["gif"])
        .pick_file();
    Ok(picked)
}

/// Opens a native OS file picker for custom notification/alarm audio files.
pub fn pick_audio_file() -> Result<Option<PathBuf>> {
    let picked = rfd::FileDialog::new()
        .set_title("Select Custom Notification Audio / Alarm - FocusGrow")
        .add_filter(
            "Audio Files (*.wav;*.mp3;*.m4a;*.flac;*.wma)",
            &["wav", "mp3", "m4a", "flac", "wma"],
        )
        .add_filter("WAV Audio (*.wav)", &["wav"])
        .pick_file();
    Ok(picked)
}

/// Opens a native OS Save File dialog for exporting a Share Card PNG image.
pub fn save_png_file(default_name: &str) -> Result<Option<PathBuf>> {
    let picked = rfd::FileDialog::new()
        .set_title("Save FocusGrow Share Card PNG")
        .add_filter("PNG Image (*.png)", &["png"])
        .set_file_name(default_name)
        .save_file();
    Ok(picked)
}

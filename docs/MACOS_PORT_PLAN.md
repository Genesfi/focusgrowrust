# 🍏 FocusGrow macOS Porting Plan & Architectural Roadmap

Rencana komprehensif migrasi dan arsitektur untuk membangun dan menjalankan **FocusGrow** di **macOS**, mengacu pada pola arsitektur cross-platform yang sudah terbukti pada **`ytm-rs`**.

---

## 1. Ringkasan Eksekutif & Analisis Komparatif

Saat ini **FocusGrow** dibangun sebagai aplikasi native Windows berkinerja tinggi menggunakan `windows-rs` (Direct2D, DirectComposition, WASAPI, Win32 HWND, dan SetWinEventHook). Sementara itu, **ytm-rs** dirancang sejak awal dengan arsitektur cross-platform (`eframe`/`winit`, `wgpu`, `rodio`/`cpal`, `tray-icon`, `rfd`, dan `souvlaki`).

```mermaid
flowchart TD
    subgraph FocusGrow_Current["FocusGrow Windows Architecture"]
        Core1["focusgrow-core\n(Pure Rust Logic)"]
        Audio1["focusgrow-audio\n(WASAPI + Synth)"]
        Gfx1["focusgrow-gfx\n(D3D11 + D2D + DComp + WIC)"]
        App1["focusgrow-app\n(Win32 HWND + D2D ui.rs + SetWinEventHook)"]
    end

    subgraph FocusGrow_Target["FocusGrow Cross-Platform Architecture (Target)"]
        Core2["focusgrow-core\n(Cross-platform directories)"]
        Audio2["focusgrow-audio\n(cpal backend: CoreAudio / WASAPI)"]
        Gfx2["focusgrow-gfx\n(Canvas Abstraction: tiny-skia / wgpu + image crate)"]
        App2["focusgrow-app\n(winit/tao + tray-icon + rfd + NSWorkspace/Cocoa)"]
    end

    FocusGrow_Current ==>|Migrasi Bertahap| FocusGrow_Target
```

---

## 2. Audit Kesiapan per Crate

| Crate | Status Portabilitas | Perubahan Utama yang Dibutuhkan |
| :--- | :---: | :--- |
| **`focusgrow-core`** | **95% Siap** | Ganti resolusi path `%LOCALAPPDATA%` di `config.rs` dengan crate `directories` (`~/Library/Application Support/FocusGrow`). |
| **`focusgrow-audio`** | **80% Siap** | `synth.rs` (1.300+ baris) sudah 100% pure Rust PCM math. Ganti modul `wasapi.rs` dengan `cpal` (CoreAudio di Mac, WASAPI di Win). |
| **`focusgrow-gfx`** | **Perlu Refactor** | Ganti `gif_decoder.rs` (WIC COM) dengan crate `image`. Ganti DirectComposition/DXGI dengan software framebuffer atau surface `wgpu`/Metal. |
| **`focusgrow-app`** | **Refactor Besar** | Pisahkan Win32 message loop & D2D drawing (`ui.rs` 10k baris) ke canvas abstraction + `winit`/`tao`, `tray-icon`, dan `rfd`. Port `app_guard.rs` ke `NSWorkspace`/Cocoa. |

---

## 3. Strategi Teknis Berdasarkan Pola `ytm-rs`

### A. Windowing & Multi-Window Management
- **Masalah**: FocusGrow saat ini menggunakan Win32 `CreateWindowExW` untuk Main Window, Floating PiP Widget, Transparent Click-through Overlay, dan Peeking Vinyl.
- **Solusi**: Gunakan `winit` atau `tao` (seperti di `ytm-rs`).
  - `WindowAttributes::default().with_decorations(false).with_transparent(true).with_always_on_top(true)` untuk PiP Widget & Overlays.
  - Untuk macOS window traffic lights (close, minimize, zoom) gunakan `objc2-app-kit` (pola `titlebar.rs` di `ytm-rs`).

### B. Rendering UI (`ui.rs` & `focusgrow-gfx`)
- **Masalah**: `ui.rs` memanggil `ID2D1DeviceContext` secara masif (10.390 baris).
- **Pendekatan Rekomendasi (2D Canvas Abstraction)**:
  - Buat trait `CanvasRenderer` yang memiliki fungsi primitif:
    - `fill_rect(rect, color, radius)`
    - `stroke_rect(rect, color, stroke_width)`
    - `draw_text(text, font_style, point, color)`
    - `draw_path(points, is_closed, fill_or_stroke)`
    - `draw_image(bitmap, src_rect, dst_rect)`
  - Di macOS (dan cross-platform): Implementasikan backend dengan **`tiny-skia`** + `softbuffer` atau `wgpu`.
  - Di Windows: Bisa tetap memakai `Direct2D` (jika diinginkan) atau seragam menggunakan backend cross-platform.
  - Alternatif: Porting ke `egui`/`eframe` persis `ytm-rs`, namun memerlukan penulisan ulang seluruh widget visual dari awal.

### C. Audio I/O (`focusgrow-audio`)
- **Masalah**: `wasapi.rs` menggunakan COM `IMMDeviceEnumerator` dan `IAudioClient`.
- **Solusi**: Tambahkan dependency `cpal`.
  - Hubungkan buffer `SynthBank` di `synth.rs` langsung ke callback output stream `cpal::Stream`.
  - `cpal` otomatis menggunakan **CoreAudio** di macOS dengan latency sangat rendah, dan tetap bisa memakai **WASAPI** di Windows.

### D. Distraction Guard & System Hooks (`app_guard.rs`)
- **Masalah**: `SetWinEventHook` dan `OpenProcess` adalah API eksklusif Windows.
- **Solusi macOS**:
  - Gunakan `NSWorkspace` via `objc2-app-kit`:
    ```rust
    // Deteksi aplikasi aktif di depan
    let front_app = NSWorkspace::sharedWorkspace().frontmostApplication();
    let bundle_id = front_app.bundleIdentifier();
    let app_name = front_app.localizedName();
    
    // Tutup / terminate aplikasi terlarang
    front_app.terminate();
    ```
  - Deteksi System Idle time di Mac: `CGEventSourceSecondsSinceLastEventType(kCGEventSourceStateCombinedSessionState, kCGAnyInputEventType)`.

### E. System Tray & Native Dialogs
- **System Tray**: Ganti Win32 `Shell_NotifyIconW` dengan `tray-icon` (dari Tauri team, digunakan juga di `ytm-rs`).
- **File Dialog**: Ganti Win32 `IFileOpenDialog` dengan `rfd` (Rust File Dialog) yang otomatis memanggil `NSOpenPanel` native di macOS.

---

## 4. Rencana Kerja & Tahapan Implementasi (Roadmap)

### 📌 Fase 1: Pembersihan Core & Dependensi Cross-Platform
- [x] **1.1**: Update `focusgrow-core/src/config.rs`:
  - Tambahkan dependency `directories = "6.0"` di workspace.
  - Resolusi path lintas-OS via `directories::BaseDirs` (`%LocalAppData%\FocusGrow` di Windows, `~/Library/Application Support/FocusGrow` di macOS).
- [x] **1.2**: Update `focusgrow-gfx/src/gif_decoder.rs`:
  - Ganti decoder WIC dengan crate `image = "0.25"` untuk decode frame GIF, animated WebP, PNG & JPEG (lengkap dengan progressive Frame-0).
- [x] **1.3**: Update `file_dialog.rs`:
  - Ganti implementasi COM dengan `rfd::FileDialog` + guard `build.rs` untuk non-Windows.

### 📌 Fase 2: Modernisasi Audio Engine (`focusgrow-audio`)
- [x] **2.1**: Tambahkan `cpal = "0.15"` ke `focusgrow-audio` dan isolasi `windows` ke `[target.'cfg(windows)'.dependencies]`.
- [x] **2.2**: Buat modul `crates/focusgrow-audio/src/cpal_output.rs` (lengkap dengan resampler 44.1kHz → 48kHz CoreAudio & custom audio playback via `afplay` di macOS).
- [x] **2.3**: Conditionally compile `wasapi` di Windows (`#[cfg(windows)]`) dan `cpal_output` sebagai backend default di macOS/Linux (`#[cfg(not(windows))]`).

### 📌 Fase 3: Abstraksi UI Canvas & Backend Rendering
- [x] **3.1**: Definisikan interface rendering 2D generic (`CanvasBackend` di `crates/focusgrow-gfx/src/canvas.rs`).
- [x] **3.2**: Implementasikan backend cross-platform (`SkiaCanvas` dengan `tiny-skia` + `cosmic-text`) dan backend Windows (`D2DCanvas`).
- [x] **3.3**: Adaptasikan fungsi `render_ui` dan modul `ui/` agar menggambar ke `CanvasBackend` ketimbang langsung ke `ID2D1DeviceContext` (seluruh modul UI — `dashboard.rs`, `modals.rs`, `ambient_mixer.rs`, `guard_panel.rs`, `settings.rs`, `share.rs`, `stats.rs`, `timer_visuals.rs`, `pip.rs` — sudah 100% `CanvasBackend` dengan hook bitmap D2D di `d2d_hooks.rs`).

### 📌 Fase 4: Windowing & Event Loop
- [x] **4.1**: Tambahkan `winit` + `softbuffer` ke `focusgrow-app` (`[target.'cfg(not(windows))'.dependencies]`).
- [x] **4.2**: Pisahkan entry point & modul Win32 dengan `#[cfg(windows)]` dan tambahkan `platform/macos.rs` (`winit` + `softbuffer` + `SkiaCanvas` + `render_ui_canvas`).
- [x] **4.3**: Implementasikan Floating PiP dasar (`with_decorations(false)`, `with_transparent(true)`, `WindowLevel::AlwaysOnTop` saat PiP aktif).

### 📌 Fase 5: Porting Distraction Guard (`app_guard.rs`)
- [x] **5.1**: Buat modul `platform/macos_guard.rs` menggunakan `objc2-app-kit`.
- [x] **5.2**: Implementasikan hook aktivasi aplikasi (`NSWorkspaceDidActivateApplicationNotification`).
- [x] **5.3**: Implementasikan fungsi idle time (`CGEventSourceSecondsSinceLastEventType`) dan force close (`NSRunningApplication::terminate`) via Cocoa.

### 📌 Fase 6: Packaging & Distribusi macOS (`FocusGrow.app`)
Mengadopsi struktur `macos/` dari `ytm-rs`:
- [x] **6.1**: Buat `macos/Info.plist`:
  - Identifier: `com.focusgrow.app`
  - Hak akses: Accessibility API (`NSAccessibilityUsageDescription`) untuk distraction guard.
- [x] **6.2**: Buat skrip `macos/bundle.sh`:
  - Build target: `cargo build --release --target aarch64-apple-darwin` (Apple Silicon) & `x86_64-apple-darwin` (Intel) dengan fallback single-arch host.
  - Susun direktori bundle: `FocusGrow.app/Contents/MacOS` dan `FocusGrow.app/Contents/Resources`.
  - Buat icon `.icns` dari `ui/icon.png` via `sips` dan `iconutil`.
  - Ad-hoc codesign: `codesign --force --sign - FocusGrow.app`.

# 🪴 FocusGrow

<p align="center">
  <img src="ui/icon.png" width="88" height="88" alt="FocusGrow Logo" /><br>
  <b>A lightweight, hardware-accelerated desktop productivity suite for Windows &amp; macOS featuring Dual Focus modes, real-time app &amp; website blocking, Spotify &amp; YouTube Music vinyl sync, offline procedural soundscapes, automated prayer times schedule enforcement, and productivity analytics.</b>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11%20%7C%20macOS%2012%2B-0078D6?logo=apple" alt="Platform">
  <img src="https://img.shields.io/badge/Language-Rust%202021-orange?logo=rust" alt="Rust">
  <img src="https://img.shields.io/badge/Graphics-Direct2D%20%7C%20Skia%20(tiny--skia)-blueviolet" alt="Graphics">
  <img src="https://img.shields.io/badge/Memory-~10%20MB%20PiP%20%7C%20~15%20MB%20Full-brightgreen" alt="Memory ~10 MB PiP | ~15 MB Full">
  <img src="https://img.shields.io/badge/Audio-WASAPI%20%7C%20cpal%20CoreAudio-green" alt="Audio">
  <img src="https://img.shields.io/badge/Media%20Sync-Spotify%20%7C%20YT%20Music-1DB954?logo=spotify" alt="Media Sync">
  <img src="https://img.shields.io/badge/License-GPLv3-blue" alt="License: GPL-3.0">
</p>

> ⚡ **Ultra-Lightweight Footprint:** Built in pure native Rust (`Direct2D` on Windows, `SkiaCanvas` + `winit`/`softbuffer` on macOS) with zero WebView/Electron overhead — FocusGrow uses **only ~10 MB RAM in PiP mode** and **~15 MB RAM in full dashboard mode** (compared to **~50 MB** for the built-in Windows Clock/Timer app), making it ideal as an always-on desktop focus timer.

---

## 📸 Interface Showcase

### 1. Main Dashboard & Live Distraction Guard
<p align="center">
  <img src="docs/screenshots/main_dashboard.jpg" width="90%" alt="FocusGrow Main Dashboard" />
</p>
<p align="center">
  <b>Main Dashboard:</b> Pomodoro timer over progressive animated GIF backdrop, Daily Goal multi-tier lap progress &amp; Posture Habit shield, and real-time Blocked Apps &amp; Browser Tab monitor.
</p>

---

### 2. Floating PiP Mini Widget, Dynamic Capsule, Peeking Vinyl & Sprout Growth
| Standard Card PiP | Dynamic Island Capsule (Glass) | Rotating Album Art Capsule | Peeking Vinyl Companion |
| :---: | :---: | :---: | :---: |
| <img src="docs/screenshots/pip_compact_widget.png" height="190" alt="Compact Card PiP" /> | <img src="docs/screenshots/pip_capsule_minimal.png" height="190" alt="Dynamic Capsule Minimal" /> | <img src="docs/screenshots/pip_capsule_spinning_art.png" height="190" alt="Rotating Album Art Capsule" /> | <img src="docs/screenshots/peeking_vinyl_companion.png" height="190" alt="Peeking Vinyl Companion" /> |

<p align="center">
  <i>Always-on-top Picture-in-Picture mini timer (~10 MB RAM vs ~50 MB on the built-in Windows Timer) with live YouTube Music ticker, resizable Dynamic Island Capsule with rotating album art backdrop, desktop-transparent Peeking Vinyl sleeve, and vector Sprout Plant Growth mode.</i>
</p>

---

### 3. Customization, GIF Backdrop, Soundscape Mixer & Prayer Times
<p align="center">
  <img src="docs/screenshots/settings_appearance.png" width="48%" alt="Settings and Appearance" />
  &nbsp;
  <img src="docs/screenshots/gif_backdrop_controls.png" width="48%" alt="Custom GIF Controls" />
</p>
<p align="center">
  <b>Appearance &amp; GIF Controls:</b> 6 timer ring styles, Stealth click-to-hide timer with <i>Hover to Peek</i>, accent palette with high-contrast complementary extraction, and progressive Custom GIF management.
</p>

| Offline Soundscape Mixer | Prayer Schedule & Ihtiyat Offset |
| :---: | :---: |
| <img src="docs/screenshots/soundscape_mixer.png" height="310" alt="Focus Soundscape Mixer" /> | <img src="docs/screenshots/prayer_times.png" height="310" alt="Prayer Times Schedule" /> |

<p align="center">
  <b>Audio &amp; Prayer Guard:</b> 11-track offline WASAPI procedural audio mixer with 8 factory presets and auto-saving Custom Presets, alongside astronomical prayer times, Auto GPS / city search, adjustable schedule offset, and anti-bypass 15-minute screen lock.
</p>

---

### 4. Focus Analytics, Productivity Flow & Share Card
<p align="center">
  <img src="docs/screenshots/analytics_heatmap.png" width="48%" alt="Focus Statistics and Contribution Heatmap" />
  &nbsp;
  <img src="docs/screenshots/app_usage_breakdown.png" width="48%" alt="Application Usage Breakdown" />
</p>
<p align="center">
  <img src="docs/screenshots/productivity_flow_tooltip.png" width="90%" alt="24-Hour Productivity Flow Curve with Hover Tooltip" />
</p>
<p align="center">
  <img src="docs/screenshots/productivity_share_card.png" width="46%" alt="Focus Productivity Share Card" />
</p>
<p align="center">
  <b>Analytics &amp; Reporting:</b> Today / Yesterday / Week / Month / 3 Months periods, 34-week contribution heatmap, categorized app breakdown, 24-hour flow tooltips with app icons, and 1-click Share Card PNG / clipboard export.
</p>

---

### 5. Real-Time Blocker & Full-Screen Break Overlays
<p align="center">
  <img src="docs/screenshots/restricted_app_warning.png" width="52%" alt="Restricted App Countdown Warning" />
  &nbsp;
  <img src="docs/screenshots/website_cooldown_blocker.png" width="43%" alt="Website Cooldown Blocker" />
</p>
<p align="center">
  <img src="docs/screenshots/fullscreen_break_overlay.png" width="48%" alt="Full-Screen Break Overlay" />
  &nbsp;
  <img src="docs/screenshots/neutral_overstay_overlay.jpg" width="48%" alt="Neutral App Overstay Guard Overlay" />
</p>
<p align="center">
  <i>Event-driven <code>SetWinEventHook</code> &amp; UI Automation distraction guard across single or all monitors, with 5-second close countdowns, viewport-scoped neutral overstay locks with productive keyword exemptions, emergency website passes, and multi-monitor rest/prayer locks.</i>
</p>

---

## ✨ Key Capabilities

### 🎯 Dual Focus Modes & Smart Timer
- **Productive Focus & Posture Guard**: Configurable focus/break durations, break skipping, 6 vector ring themes (`Classic`, `Hourglass`, `Liquid Wave`, `Blocks`, `Dots`, `Orbit`), **multi-tier Daily Goal lap rings** (`2x`, `3x`, ...), and **Stealth Mode** (click timer digits to hide, hover to peek).
- **Posture Guard HUD**: Non-intrusive top-edge Dynamic Island pill (`health_hud.rs`) for posture, hydration, and upcoming prayer alerts.
- **Anti-Drift & Auto-Pause**: Sleep/suspend time gap protection and keyboard/mouse idle auto-pause (`GetLastInputInfo`).

### 🛡️ Distraction Guard & Companion Sync
- **App & Tab Inspector**: Hooks foreground transitions via `SetWinEventHook` + inspects Chromium/Edge/Firefox URLs via Windows UI Automation.
- **HTTP Bridge (`0.0.0.0:8766`) & QR Mobile Sync**: Connects browser extensions and Android companion with live cooldown passes, active tab context sync, and QR onboarding.
- **Smart Neutral Overstay Guard**:
  - **Productive Browser Keywords**: Configurable URL/title/domain keywords in **Settings → Session** (e.g., `tutorial`, `mv`, `pinterest.com`, `deviantart.com`, `tbm=isch`) classify matching research/tutorial tabs as productive and exempt them from restricted-site blocking (while keeping YouTube `/shorts/` blocked).
  - **Viewport-Scoped Soft-Block & Bounded Snooze**: Locks the content viewport while keeping the top browser tab/address bar and taskbar clickable to open or switch to productive workspaces, with up to 2× 5-minute `[Esc]` snoozes before requiring 2 minutes of sustained focus to unlock.
- **Full-Screen Overlays**: Multi-monitor `FocusBlock`, `RestBreak`, `PrayerBreak`, `PrayerCountdown` (5s), and `AutoCloseWarning` (5s) screens with randomized motivational quotes.

### 🕌 Prayer Times & Anti-Bypass Lock
- **Astronomical Prayer Times Calculation**: Subuh (`20°`), Isya (`18°`), Ashar Syafi'i, Dzuhur, Maghrib, and Dhuha with adjustable **Schedule Offset** (`-15` to `+15` mins).
- **Location Picker & Auto GPS**: **Auto GPS** via Windows `GeoCoordinateWatcher` + `ip-api.com` fallback, 34 offline preset cities, and live OpenStreetMap Nominatim search.
- **Anti-Bypass 15-Minute Window**: Computed from local wall-clock time so closing and reopening FocusGrow mid-prayer still enforces the remaining break window.

### 🎵 Media Sync, Vinyl & Audio Experience
- **Dual Media Sync (Spotify & YouTube Music)**:
  - **Native Windows SMTC Bridge (`smtc.rs`)**: Synchronizes with **Spotify Desktop** and **Spotify Web Player** (Edge, Chrome, Brave, Firefox, Opera) via Windows System Media Transport Controls. Features zero-latency stream cover art decoding, Play/Pause/Next/Prev controls, and dynamic complementary color extraction.
  - **YTMPX WebSocket Integration (`ws://127.0.0.1:8765`)**: Low-latency bi-directional sync for YouTube Music (Web extension & Tauri desktop app) with automated Google CDN cover art resolution and fallback.
  - **Smart Non-Music Filter**: Intelligently rejects regular YouTube videos, video streams, and podcasts (`MediaPlaybackType::Video`) so media controls only focus on your music flow.
  - **Window Toggle & Minimize**: 1-click minimize and restore for Tauri desktop app, PWA, and browser tabs with intelligent window station resolution.
  - **Peeking Vinyl Companion**: Desktop-transparent spinning vinyl record with live marquee track/artist ticker.
- **Instant Progressive GIFs**: WIC Frame-0 streaming on launch followed by background frame append (`gif_decoder.rs`), supporting `Circle` and `Full` display styles and up to 5 recent GIFs.
- **WASAPI Procedural Mixer**: 100% offline DSP synthesis (`Mechanical Typing`, `Cozy Campfire`, `Night Crickets`, `Rain on Window`, `Heavy Downpour`, `Night Breeze`, `Wall Clock Tick`, `Crowded Cafe` English, `Tokyo Cafe` Japanese, `Ocean Tide Waves`, `Zen Alpha 432Hz`) with seamless auto-saving `Custom 1` & `Custom 2` preset slots + custom alert audio files.

---

## 🏗️ Workspace Structure

| Crate | Purpose | Modules |
| :--- | :--- | :--- |
| **`focusgrow-core`** | Domain state, timer, stats, prayer & config | `config.rs`, `timer.rs`, `stats.rs`, `guard.rs`, `prayer.rs`, `gif_store.rs`, `migrate.rs` |
| **`focusgrow-gfx`** | Cross-platform `CanvasBackend`, D2D/DirectComposition & Skia | `canvas.rs`, `d2d_canvas.rs`, `skia_canvas.rs`, `dcomp.rs`, `gif_decoder.rs`, `color_extract.rs`, `vinyl_renderer.rs` |
| **`focusgrow-audio`** | Cross-platform `cpal` CoreAudio/WASAPI synth & chimes | `lib.rs`, `cpal_output.rs`, `wasapi.rs`, `synth.rs` |
| **`focusgrow-app`** | Desktop app, `CanvasBackend` UI, platform shells & bridges | `main.rs`, `app/*`, `ui/*`, `platform/*`, `app_guard.rs`, `smtc.rs`, `overlay.rs`, `health_hud.rs`, `peeking_vinyl.rs`, `http_bridge.rs`, `ytmpx.rs`, `qr.rs`, `file_dialog.rs`, `tray.rs` |

---

## 🛠️ Build, Test & Run

### Prebuilt Releases
Download ready-to-run **Windows (`.exe` / `.zip`)** and **macOS Universal (`.dmg` / `.zip` for Apple Silicon & Intel)** builds from the [GitHub Releases](../../releases) page. See [CHANGELOG.md](CHANGELOG.md) for release history.

> 🧩 **Browser Extensions Included:** Both the Windows `.zip` and macOS `.zip`/`.dmg` packages include `extensions/extension-focusgrow` (website blocker) and `extensions/extension-ytmpx` (YouTube Music sync). Load them in Chrome/Edge/Brave via `chrome://extensions` → **Developer mode** → **Load unpacked**.

### Windows Prerequisites & Commands
- **Windows 10 / Windows 11 (x64)**
- **Rust toolchain** (`stable-x86_64-pc-windows-msvc`) with Visual Studio Build Tools (MSVC + Windows SDK)

```powershell
# Run workspace unit tests
cargo test --workspace

# Build optimized release binary
cargo build --release --package focusgrow-app
# Output: target\release\FocusGrow.exe

# Build complete Windows installer with Inno Setup 6:
.\build_installer.bat
# Output: dist\FocusGrow_Setup_v1.0.0.exe
```

### macOS Prerequisites & Commands
- **macOS 12+** (Apple Silicon `aarch64-apple-darwin` & Intel `x86_64-apple-darwin`)
- **Rust toolchain** + Xcode Command Line Tools (`xcode-select --install`)

```bash
# Run workspace unit tests
cargo test --workspace

# Build Universal FocusGrow.app bundle (Apple Silicon + Intel)
chmod +x macos/bundle.sh
./macos/bundle.sh
# Output: target/macos/FocusGrow.app
```

---

## 📁 Local Storage

All data is stored locally under:
- **Windows:** `%LocalAppData%\FocusGrow\`
- **macOS:** `~/Library/Application Support/FocusGrow/`

Contents:
- `config.json` — Timer preferences, theme, blocked apps/sites, audio mix, and prayer coordinates/offset.
- `stats.json` — Daily/hourly focus logs, work windows, and streak state.
- `gifs/` — Local animated GIF library.

Legacy WebView2 `focusgrow_data.json` data is imported automatically on first run.

---

## 📄 License

Distributed under the GNU General Public License v3.0 (GPL-3.0). See [LICENSE](LICENSE).

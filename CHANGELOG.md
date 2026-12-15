# Changelog

All notable changes to **FocusGrow** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.0.0] - 2026-12-15

### Added
- **Cross-Platform Graphics Engine (`focusgrow-gfx`)**:
  - `CanvasBackend` trait abstracting 2D rendering, clipping, arcs, paths, and text measurement.
  - `D2DCanvas` backend on Windows (Direct2D + DirectWrite + DirectComposition).
  - `SkiaCanvas` backend on macOS/offscreen (`tiny-skia` + `cosmic-text`).
  - Cross-platform GIF decoder powered by `image` crate (`gif_decoder.rs`).
- **Cross-Platform Audio Engine (`focusgrow-audio`)**:
  - `cpal` audio output with automatic 44.1 kHz → 48 kHz linear resampling and macOS `afplay` support.
  - Procedural ambient soundscape mixer (Rain, Fireplace, Thunder, Wind, Waves, Cricket) and chime alerts.
- **macOS Support (`focusgrow-app`)**:
  - Native frameless/transparent windowing & event loop via `winit` + `softbuffer` + `SkiaCanvas`.
  - Floating Always-On-Top Picture-in-Picture (PiP) & Capsule mini-timer modes.
  - macOS Distraction Guard (`platform/macos_guard.rs`) via Cocoa (`NSWorkspace`, `NSRunningApplication`, `NSWorkspaceDidActivateApplicationNotification`, `CGEventSourceSecondsSinceLastEventType`).
  - Universal macOS `.app` bundle packaging (`macos/Info.plist` & `macos/bundle.sh`) producing `.zip` and `.dmg`.
- **Ultra-Lightweight Footprint**:
  - ~10 MB RAM in PiP mode and ~15 MB RAM in full dashboard mode.
- **Release & CI Automation**:
  - Multi-platform CI (`windows-latest` + `macos-latest`) in `.github/workflows/ci.yml`.
  - Automated multi-platform release workflow (`.github/workflows/release.yml`) for Windows `.exe`/`.zip` and macOS Universal `.zip`/`.dmg` (bundled with `extension-focusgrow` and `extension-ytmpx` browser extensions).
  - Cross-platform HTTP bridge (`0.0.0.0:8766`) enabled on both Windows and macOS.

### Changed
- Modularized `focusgrow-app` into clean `app/*`, `ui/*`, and `platform/*` modules.
- Migrated all `ui/` modules (`dashboard`, `pip`, `timer_visuals`, `modals`, `settings`, `stats`, `share`, `guard_panel`, `ambient_mixer`) to `CanvasBackend`.
- Migrated config/data paths to `directories::BaseDirs` and native file dialogs to `rfd`.
- Updated project license to **GPL-3.0-only**.

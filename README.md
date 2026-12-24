# Muse Number Three Plus Three Lite

Lightweight Windows 11 multi-Muse cockpit. Six Muse slots, Surf Fed, Git-fed, Mail, Social.

Built with Tauri and the WebView2 engine already in Windows 11. No bundled Chromium, so the installer and idle memory stay small compared with the Electron build.

Each Muse slot keeps its own session folder, so six separate Muse logins stay separate.

Status: v0.1.0 spike. Separate logins and connector popup routing are being proven on Windows before feature parity is claimed.

Unsigned installer: SmartScreen, More info, Run anyway.

## v0.2.0 interface pass

Modern monochrome chrome with real line icons, accent color picker (6 accents), comfortable/compact density, hideable Muse bottom bar, Ctrl+K command palette, back/forward/reload controls, Surf Fed address bar, Ctrl+1 to 6 by Muse number, Ctrl+Tab mode cycling. Smoothness is transform and color transitions only, 160ms, no blur, no glow, no animation timers, reduced-motion respected. Settings persist locally.

## Parity rule (Git-FED, 2026-12-24)
Important edits land in BOTH versions: Lite and the heavier Electron app.
Exception: lightweight-only edits (hibernate, no-bundled-Chromium work) stay in Lite.

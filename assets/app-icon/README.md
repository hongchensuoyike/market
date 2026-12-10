# App icon

![Market icon](app-icon-256.png)

`app-icon.svg` is the master: a 1024 × 1024 rounded tile with three ascending candles, using the
app's own colours from `src/theme.rs` — brand blue `#4C8DFF` at the low end, the up colour
`#29C281` at the high end, on a `#1A2233` to `#06070B` tile. The corners are transparent, so each platform
applies its own mask.

- `app-icon-1024.png` … `app-icon-16.png`: one render per size, for store listings, favicons and
  platform icon sets.
- `app-icon.ico`: 16–256 px frames for a Windows executable resource.

`scripts/make-app-icon.ps1` regenerates every file from the SVG (headless Chrome or Edge plus
System.Drawing; no extra Rust dependency). `app-icon-512.png` is also the source for the Android
launcher mipmaps: `scripts/make-android-icons.ps1` resizes it into `android/res/mipmap-*` (the APK
then carries its own icon instead of reading `assets/` at run time).

The desktop build shows it: `build.rs` embeds `app-icon.ico` as the Windows executable's icon
resource (id 1, `rc.exe` from the Windows SDK), so Explorer draws the file with it and the window
loads it without decoding anything; `src/icon.rs` hands each window that resource on Windows and
`app-icon-256.png`, compiled into the binary, everywhere else. No desktop target reads a file at
run time.

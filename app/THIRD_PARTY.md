# Third-party notices

The device discovery/provider and Apple authentication flows are adapted from
[nab138/iloader](https://github.com/nab138/iloader), commit
`80142ff82fc3dfa7312d77ea6151b4d20090151b` (MIT).
The exact upstream license is included in `licenses/iloader-MIT.txt`.

The iloader name, logo, icons and other branding assets are not used in this app.
iReSign is an independent prototype and is not an official iloader release.

Signing is performed by `isideload 0.5.2`; device communication uses
`idevice 0.1.68`. Optional Windows autostart uses `winreg 0.56` (MIT). The
single-instance guard uses `tauri-plugin-single-instance` (Apache-2.0 OR MIT).

The built-in Anisette provider (`macadi.rs`) emulates Apple's `CoreADI` 4.19
`x86_64` slice inside a pure-Rust `icicle-vm` sandbox:

- `icicle-vm` / `pcode` from [icicle-emu/icicle-emu](https://github.com/icicle-emu/icicle-emu)
  (dual-licensed MIT OR Apache-2.0: `licenses/icicle-emu-LICENSE-MIT.txt`,
  `licenses/icicle-emu-LICENSE-APACHE.txt`).
- Embedded Ghidra x86-64 SLEIGH processor definitions (`src-tauri/assets/x86-sleigh.zip`,
  Apache-2.0: `licenses/ghidra-Apache-2.0.txt`).
- Minimal Mach-O loader and synthetic macOS userland stubs derived from
  [sacca97/os-findmy-e](https://github.com/sacca97/os-findmy-e) (`374d838`, MIT:
  `licenses/os-findmy-e-MIT.txt`) and `parawanderer/OpenTagViewer`.
- Apple's `CoreADI` 4.19 `x86_64` binary is NOT bundled or redistributed with iReSign.
  At first run of the built-in mode, the app downloads the pinned 3.47 MB payload
  range directly from Apple's CDN (`iTunes12.8.3.dmg`) and verifies two pinned
  SHA-256 digests before caching `CoreADI.x86_64` locally.

The optional local WSL Anisette service documented for historical reference is
built from [Dadoum/anisette-v3-server](https://github.com/Dadoum/anisette-v3-server)
version `2.2.2`, commit `684895737aaf1a1c4586fcd5b67509ffd500a36c`. That
repository declares no license and is no longer accepted by Apple (`-80045`).

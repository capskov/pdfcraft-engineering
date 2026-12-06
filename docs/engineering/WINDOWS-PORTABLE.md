# PDFCraft Engineering · Windows x64

PDFCraft Engineering is an independent fork of [upstream PdfCraft](https://github.com/storytold/pdfcraft), not an ArtCraft product. This ZIP does not install anything, take over file associations, or enable update checks.

## Use

1. Extract the **entire** ZIP to a writable folder.
2. Run **PDFCraft-Engineering.exe**. Keep the `models` folder beside it for offline OCR.
3. Personal settings and recovery files normally stay in `PdfCraftEngineeringData` next to the executable. Keep that folder and your PDFs out of any public upload. For a later manual upgrade, extract the new release to a different folder and keep the old folder until you have confirmed it works.
4. For shared-CRT builds, install Microsoft's [Visual C++ Redistributable x64](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist) if Windows reports a missing runtime DLL. A portable package has no installer to do this for you.

Source and manual updates: [PDFCraft Engineering on GitHub](https://github.com/capskov/pdfcraft-engineering). Check the SHA-256 file alongside the ZIP before running a freshly downloaded build.

## Build and package

From a developer PowerShell with Visual Studio C++ Build Tools, Windows SDK, Git, Rust 1.95 or newer, and the `x86_64-pc-windows-msvc` target installed:

```powershell
pwsh -NoProfile -File packaging/windows/engineering-portable.ps1 -Version 0.23.2-engineering.1
```

The output is under `dist/engineering`; an existing archive is never overwritten. Use `-SharedCrt` if deliberately using the shared MSVC runtime, or `-SkipBuild -BuildDirectory <path>` for matching already-built **release** binaries with resource metadata. If optional craft-fonts were embedded, pass the exact same `CRAFT_FONTS_DIR` at packaging; the script stages their licences. The OCR files are picked from the repository's attribution manifest and checksum-verified; no customer content is used. Run from the committed source revision for repeatability. Upstream MSI/nightly workflows are not Engineering distribution paths.

## macOS follow-up

Keep document and direction logic in the existing cross-platform crates. A future macOS build should use native `aarch64-apple-darwin`, and an independent bundle identifier `io.github.capskov.pdfcraft-engineering`, product name, icon, configuration, and manual release process. Do not distribute the upstream bundle or its trademarks as this fork. Verify title, opening files, keyboard menus, saving/printing and OCR on real Apple Silicon before packaging and signing/notarizing with the fork's identity. This Windows ZIP is not a macOS build.

# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Stack

Static HTML + CSS + JS (zero build dependencies, ready for GitHub Pages)

## Users

Windows 10/11 (x64) users who want to sideload `.ipa` apps onto their personal iPhone and keep them signed without owning a Mac or trusting third-party Anisette servers. Mixed technical level — includes first-time sideloaders who need plain onboarding and protection against mistakes.

## Product Purpose

iReSign signs, installs, and automatically renews user-supplied `.ipa` packages on iPhone via personal Apple ID from Windows. The mini-site (`index.html` and `privacy.html`) explains how local signing works, provides direct verified downloads with SHA-256 checksums, guides first-run setup (Apple Devices / iTunes, Trust, iOS Developer Mode), and documents data handling cleanly for both user trust and potential Microsoft Store submission.

## Positioning

Local macOS `CoreADI 4.19` x86_64 emulation inside an embedded `icicle-vm` sandbox: no Windows iCloud installation required and no external community Anisette server handles device data. Password and 2FA codes stay strictly in memory, optional session persistence uses Windows Credential Manager (`dev.iresign.desktop.v1`), and the background tray daemon renews 7-day certificates over USB or Wi-Fi sync.

## Operating Context

- Desktop companion site distributed at `https://smmisha.github.io/iReSign/` alongside GitHub Releases at `https://github.com/smmisha/iReSign/releases`.
- Three supported UI/site/installer languages: Russian (`ru`), Ukrainian (`uk`), and English (`en`), auto-detected from browser/OS locale (`ru-UA` -> `ru`, `uk-UA` -> `uk`, fallback `en`).
- Honest disclosure on Windows SmartScreen (no paid EV/OV publisher certificate yet), free Apple Account limits (7 days, up to 3 installed apps), and iOS Developer Mode / certificate trust setup.

## Capabilities and Constraints

- Built-in local `CoreADI` downloads only a verified 3.47 MB payload range from `secure-appldnld.apple.com` on first run and connects exclusively to `gsa.apple.com`.
- Supports NSIS installer (`iReSign_0.1.0_x64-setup.exe`, languages: English, Russian, Ukrainian), portable binary (`iReSign.exe`), and Microsoft Store MSIX (`socialmediamisha.iReSign`, Store ID `9NNP62G8MCJC`, v0.1.0.0).
- Open undecided/future facts: no paid PE Authenticode certificate is currently attached to direct GitHub `.exe` builds (while the Microsoft Store package is Store-signed).

## Brand Commitments

- Name: **iReSign** (`iR` emblem `#d1edb0` background / `#183918` ink).
- Established visual world from the Windows desktop app: deep slate ground (`#10141d`), elevated charcoal cards (`#171d29`), crisp hairline borders (`#2b3446`), and sage-lime primary accent (`#c6e3a8` / `#d8edc2`), restrained utilitarian craft, no hype or decorative bloat.

## Evidence on Hand

- Live Windows desktop implementation in `app/` (`dev.iresign.desktop`, v0.1.0), Microsoft Store listing (`https://apps.microsoft.com/detail/9nnp62g8mcjc`), NSIS installer and portable binary verified on Windows 11 + iPhone, `app/PRIVACY.md`, `FIRST-RUN.md`, and `ANISETTE.md`.
- No paid user testimonials, external press reviews, or telemetry metrics exist; never fabricate them.

## Product Principles

- Transparency builds trust before asking for an Apple ID: state exact network destinations and local storage guarantees.
- Lower the entry threshold with real first-run prerequisites and clear recovery paths rather than marketing slogans.
- Separate claims from proof: show the actual three-stage signing/renewal pipeline and exact SHA-256 verification.

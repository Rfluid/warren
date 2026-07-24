---
id: gpui-markdown-mermaid-svg
type: lesson
title: GPUI markdown Mermaid previews use generated SVG images
status: current
version: 0.1.0
last_updated: 2026-06-29
last_verified: 2026-06-29
discovered: 2026-06-29
source_task: 2026-06-29-003-improve-markdown-preview-rendering
source_refs:
  - path: crates/warren-ui/src/app/markdown.rs
  - path: Cargo.toml
owner: "@rfluid"
confidence: medium
tags: [gpui, markdown, mermaid, ui]
supersedes: ~
---

# GPUI markdown Mermaid previews use generated SVG images

## What
For Warren's MIT workspace, do not copy Zed's GPL `mermaid_render` crate. Use a
compatible renderer to generate SVG, then display it in GPUI 0.2.2 with
`Image::from_bytes(ImageFormat::Svg, ...)` and `img(Arc<Image>)`.

## Why it matters
Zed's markdown implementation is useful as a behavioral reference, but its
Mermaid adapter is both license-sensitive and tied to Zed-internal UI/theme
crates. Treating it as copyable would create a legal and dependency problem.

## How to apply
When adding generated diagram/image previews to Warren UI, keep the renderer
desktop-only, preserve source-code fallback, and route SVG bytes through GPUI's
image element rather than looking for Zed monorepo-only helpers such as
`render_single_frame`.

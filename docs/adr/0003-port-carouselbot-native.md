# Port Carouselbot's model into native Rust

Status: narrowed by ADR-0005. The native model, renderer, project store, one
crop and export remain. The three-pane editor, project folders, text editor,
history, clipboard, TikTok preview and video are not in the linear export flow;
they remain future work and existing project data stays readable.

Carouselbot is an MIT-licensed local-first carousel editor. The owner wants every Carouselbot feature in Negs, in native Rust, not a webview and not an MCP tool. Port its editor model and behaviour into `app/` and the shared Rust crates, with attribution in `THIRD_PARTY_NOTICES.md`. The port keeps project folders, per-slide formats, assets, fonts, text layers, image layers, solid slides, history, layer clipboard, TikTok safe-area preview, PNG export, and video export. It leaves out the browser store, MCP companion, AI agent control, Cloudflare deploy, domain migration, and web share.

## Consequences

- The app owns one renderer for preview and export. A slide is rendered to pixels at 1080 design width and shown as a downscale; the export writes the same pixels.
- Carouselbot's crop, pan and zoom on the base image are replaced by ADR-0002. Image layers keep their own frame.
- Imported font files are copied into the project's `assets/fonts/`. A system font chosen by family is a reference; if it is missing, the project says so and blocks export.
- Video export adds a Linux media dependency. The target includes it; it ships after the still-photo editor.
- Carouselbot's tests are the behaviour checklist. Port the cases that apply and skip browser-only cases.

# Project rules

- Use English as the primary language for code, documentation, and user-facing text.
- Use four spaces per indentation level; do not use tabs for indentation.
- Organize application code by feature. Keep feature-specific UI, behavior, and data together; use `src/app` for composition and `src/shared` only for code used across features. On the Rust side, group code by domain and keep Tauri entry points thin.
- Keep modules focused on one responsibility. Prefer small modules (roughly 300 lines or fewer); split larger modules at meaningful boundaries when changing them. This is a guideline, not a hard limit: cohesion and readability take priority over an arbitrary line count.
- Keep cross-feature dependencies explicit and avoid moving feature-specific code into shared modules prematurely.

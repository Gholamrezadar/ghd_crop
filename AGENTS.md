# Agent guidance

- Read [DESIGN.md](docs/DESIGN.md) before changing or implementing the app; it is the source of truth for product behavior and architecture.
- Keep the Rust core independent of egui so both the GUI and a non-GUI CLI can use the same image operations and settings.
- Favor fast, readable, modular code with useful comments where behavior is not obvious. Keep the UI modern, restrained, and icon-led; provide tooltips and keyboard shortcuts instead of persistent explanatory text.
- Preserve non-destructive editing and remembered settings across saves. Do not silently discard the user's image or settings.
- Verify changes with relevant formatting, tests, and builds; report anything that could not be verified.
- egui UI code can be very convoluted, make sure to add comments above sections of UI code that marks what this section is meaningfully in the UI

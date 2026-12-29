# ghd_crop — product and design

## Product goal

ghd_crop is a fast, small Rust screenshot-cropping utility. Its primary job is to turn a screenshot already on the clipboard into a cropped/resized image and save it with as few actions as possible. The common flow is: take a screenshot, open the app (which automatically loads the clipboard image), then press **Save** (or Ctrl+S). Keep the interface simple and approachable, but polished enough to feel like a purpose-built modern desktop app—not default egui widgets.

## Architecture

- Use Rust and egui for the graphical client.
- Keep the image-processing/settings core independent from egui and platform UI. GUI and CLI should call the same core APIs; do not mix image operations into UI event/render code.
- Organize the app into small, readable modules. Prioritize fast startup/runtime and avoid heavyweight work on the UI thread where practical.
- Support a non-GUI command-line mode using the same core for image operations.
- Keep code readable, with comments for non-obvious logic rather than narrating obvious code.

## Main window and visual language

- The main view is an image canvas, with a thin toolbar at the top and a compact status bar at the bottom.
- Use custom styling and carefully composed controls so the app feels web-like and intentional. Avoid the appearance of unstyled/basic egui controls. Keep visual clutter low, use clear hierarchy, and prefer recognizable icons with hover tooltips that explain labels and shortcuts.
- Toolbar actions: Open image (Ctrl+O), Paste (Ctrl+V), Save (Ctrl+S), settings/format dialog (its button shows the active format as icon + text), crop, crop-margin inputs with a link toggle, background-color swatch/color picker, output-resolution controls (a mode dropdown for Original / Pixels / Fraction plus user-editable preset sizes, W × H dimension inputs with a proportion link), and a far-right Reset control. Presets are plain `W × H` entries: each row has a delete button, and a save button at the end of the dropdown stores the current output size as a new preset. Small blue notification dots mark controls whose setting differs from its default: the crop icon when the crop trims pixels (margins not all zero), and the resolution dropdown when the output size differs from the loaded image's native size.
- Status bar: image/output resolution, cursor image coordinates, the color under the cursor, and terse interaction hints (canvas navigation plus Alt+click to pick a color).
- Provide in-app toast feedback for transient confirmations such as copied color values.

## Image workflow and interaction

- On opening the app, attempt to load/paste an image from the clipboard automatically. Also provide an explicit Paste action. The "+" toolbar button (and Ctrl+O) opens a native file-open dialog to load an image, replacing the current one; handle empty clipboard or unavailable clipboard access gracefully.
- Canvas navigation: ordinary scroll zooms; Ctrl+scroll zooms; Shift+scroll pans horizontally; Alt+scroll pans vertically. The `0` key fits the image to the view. Keep these gestures discoverable through tooltips/help without adding persistent instructional clutter.
- Cropping is non-destructive. The Crop action shows draggable crop handles and darkens the area outside the crop, Photoshop-style. Crop is applied after the resolution step: the output size describes the full image and the crop cuts a region out of the resized result. Crop margins can also be typed in the toolbar (left/right/top/bottom), which stays in sync with the canvas handles. A link toggle decides whether editing one margin moves all four together — dragging shifts every side by the same delta (preserving their differences) and typing sets every side to the entered value — or only that side; the canvas handles stay free-form either way. Saving applies the current crop to the exported result without altering the source image in memory.
- The background color defaults to black. Clicking its swatch opens a picker showing the current color and copyable representations: RGB hex, RGBA hex, `rgb()`, and `rgba()`. Clicking a representation copies it and shows a toast.
- Holding Alt while clicking the canvas picks the pixel color at the clicked location for the background color.

## Save, formats, and persistence

- Save opens a native file picker. Export the current non-destructive composition to the selected path.
- A settings dialog (gear action, which also displays the active output format as icon + text) configures the output format (PNG, JPEG with quality, WebP, ICO) and nothing else — resolution lives entirely in the toolbar. Make format-specific controls clear and only show relevant settings (e.g. the JPEG quality slider appears only for JPEG; a notice points to the toolbar for the ICO size limit).
- Output resolution is configured solely from the toolbar: a dropdown selects Original, Pixels (manual W × H), Fraction (scale factor), or a preset size, and the W × H inputs with a link toggle edit the dimensions directly. Presets are user-editable `W × H` entries that can be deleted or added from the current size. Pixels is the factory-default mode. Resolution is deliberately not remembered across images: whenever an image is pasted or opened, the resolution resets to that image's native size in Pixels mode, while the crop carries over (clamped to the new size). The link toggle keeps the aspect ratio when editing one dimension.
- Remember all user settings for the next session — format and quality, the preset list, crop, background color, and other export options. Settings persist automatically shortly after any change (debounced so a burst of edits is a single write) as well as after each image save, so edits survive a relaunch without needing to save an image. Persist safely and tolerate missing or invalid settings by using factory defaults. Resolution is the exception: it is stored, but every image load overrides it with the new image's native size.
- Reset restores every setting to factory defaults — crop back to none, size back to the loaded image's native resolution, format and color to defaults — but never destroys the user's resolution presets: custom sizes are kept and any factory presets the user deleted are re-added. Make this action deliberate and clear; avoid accidental resets.

## Quality bar

- The fast path (open with clipboard image, then Ctrl+S) should require minimal interaction.
- Keep source pixels and edits intact until the user explicitly clears or replaces the image. Report failures clearly and never imply a save succeeded if it did not.
- Use platform-native clipboard and save-picker behavior where available, while keeping the core portable and GUI-independent.
- Test core image operations (crop, resize, and export settings) independently of the GUI. Validate GUI interactions and keyboard shortcuts as practical.

# ghd_crop
A lightweight Rust and egui screenshot cropper with clipboard-first capture and fast export.

## Features
- Paste screenshots from the clipboard, crop and pan/zoom non-destructively.
- Export PNG, JPEG, WebP, or ICO with padding and output-size controls.
- Remember crop and export settings between saves.
- CLI image processing using the same core as the GUI.

## Requirements
- Rust toolchain with Cargo.

## Build
```sh
./build.sh
```

On Windows:
```bat
build.bat
```

## Run
```sh
./build.sh --run
```

On Windows:
```bat
build.bat --run
```

CLI processing:
```sh
cargo run -- --input screenshot.png --output crop.jpg --padding 12 --quality 90
```

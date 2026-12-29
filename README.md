# GHD Crop

A lightweight Rust and egui screenshot cropper.

![demo](demos/demo.png)

## Features

- Auto paste image from clipboard on startup.
- Resize with presets
- Crop tools
- Export PNG, JPEG, WebP, or ICO.
- Remember crop and export settings between saves. (Ideal for creating demo screenshots of an app)
- CLI image processing using the same core as the GUI.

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

## AI Usage

Completely vibecoded!

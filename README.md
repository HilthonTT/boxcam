<p align="center"><img src="assets/brand/banner.webp" alt="The boxcam logo, next to the app drawing labelled boxes around people and a bus" width="820"></p>

<p align="center">Sees what your camera sees, and tells you what it is.</p>

boxcam is a desktop app that recognises 80 kinds of things in your camera in real time, from people
and pets to cups and keyboards. It is built with Rust, [Tauri 2](https://tauri.app) and
[Leptos](https://leptos.dev). The neural network ([YOLOv8](https://docs.ultralytics.com/models/yolov8/))
is written from scratch in [`crates/vision`](crates/vision) and runs on your processor, so the
footage never leaves your computer.

![A photo with a labelled box around every person and the bus](docs/screenshots/photo.jpg)

## Features

- **Live camera:** a labelled box around everything it recognises, and below it what is in view, like
  "2 people, 1 bus". Click on one of them to see only that.
- **Photos and recordings:** saved with the boxes in them, in `boxcam` inside your pictures and
  videos folders.
- **Photo page:** open or drop a photo to see what is in it.
- **Your choice of speed:** *Fast*, *Balanced* or *Sharp*, and a minimum certainty.

| Key | |
| --- | --- |
| <kbd>P</kbd> | Take a photo |
| <kbd>R</kbd> | Start or stop recording |
| <kbd>M</kbd> | Mirror the camera |
| <kbd>F</kbd> | Fullscreen, <kbd>Esc</kbd> to leave |

## Building

### 1. Tools

Install [Rust](https://rustup.rs) and [what Tauri needs on your system](https://tauri.app/start/prerequisites/), then:

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk tauri-cli --locked
```

On Debian and Ubuntu, the camera also needs
`sudo apt install gstreamer1.0-plugins-good gstreamer1.0-plugins-bad`.

### 2. The model

boxcam needs a trained YOLOv8 model at `models/yolov8n.onnx`. It is not in this repository; export it
once with Python, in a [virtual environment](https://docs.python.org/3/library/venv.html):

```sh
pip install ultralytics onnx
yolo export model=yolov8n.pt format=onnx imgsz=640
```

Then move `yolov8n.onnx` to the `models` folder. The bigger models (`yolov8s`, `yolov8m`, ...) work
too if you give them the same file name, but they are a lot slower.

### 3. Run

```sh
cargo tauri dev                                                  # while developing
cargo tauri build --config src-tauri/tauri.bundle.conf.json      # an installer with the model inside
```

**WSL** has no access to your camera. Build and run boxcam in Windows itself, or work on the
interface with a simulated camera: `BOXCAM_FAKE_CAMERA=1 cargo tauri dev`.

## Command line

Draws the boxes on one photo and saves it in `output/`:

```sh
cargo run --release -p boxcam-cli -- images/bus.jpg
```

## Project layout

| Path | |
| --- | --- |
| `src/` | The interface (Leptos, compiled to WebAssembly) |
| `src/media/` | Camera, frames for the network, following and drawing boxes, recording |
| `src-tauri/` | The desktop app: loads the model, detects, saves files |
| `crates/core` | Types and labels that everything shares |
| `crates/vision` | The detector: ONNX reader, neural network, YOLOv8 |
| `crates/cli` | The command line tool |

## Tests

```sh
cargo test --workspace
cargo clippy --workspace --exclude boxcam-ui --all-targets -- -D warnings
cargo clippy -p boxcam-ui --target wasm32-unknown-unknown -- -D warnings
cargo run --release -p boxcam-vision --example speed -- models/yolov8n.onnx images/bus.jpg
```

The Rust tests build the desktop app, which needs a `dist` folder: run `trunk build` once before.

## License

Copyright (c) 2026 Hilthon. Licensed under the GNU Affero General Public
License, version 3 only (AGPL-3.0-only); see [LICENSE](LICENSE).

The [Figtree](https://github.com/erikdkennedy/figtree) font is licensed under the
[SIL Open Font License](public/fonts/LICENSE-Figtree.txt).

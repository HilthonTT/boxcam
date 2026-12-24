<h1 align="center">
  <img src="assets/brand/logo.svg" alt="" width="88"><br>
  boxcam
</h1>

<p align="center">Sees what your camera sees, and tells you what it is.</p>

![boxcam with labelled boxes around the people and the bus in front of the camera](docs/screenshots/live.webp)

A desktop app that recognises 80 kinds of things in real time, built with Rust,
[Tauri](https://tauri.app) and [Leptos](https://leptos.dev). Everything runs on your own computer, so
the footage never leaves it.

## Get started

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk tauri-cli --locked
pip install ultralytics onnx && yolo export model=yolov8n.pt format=onnx imgsz=640
mkdir -p models && mv yolov8n.onnx models/
cargo tauri dev
```

## Docs

- [Using boxcam](docs/usage.md): camera, history, alerts and shortcuts
- [Building](docs/building.md): what your system needs, installers and tests
- [Models](docs/models.md): getting a network, and more accurate ones
- [Architecture](docs/architecture.md): how the code is organised

## License

[AGPL-3.0-only](LICENSE), copyright (c) 2026 Hilthon. The [Figtree](https://github.com/erikdkennedy/figtree)
font has the [SIL Open Font License](public/fonts/LICENSE-Figtree.txt).

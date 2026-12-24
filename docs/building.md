# Building

## Tools

Install [Rust](https://rustup.rs) and
[what Tauri needs on your system](https://tauri.app/start/prerequisites/), then:

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk tauri-cli --locked
```

On Debian and Ubuntu, the camera also needs:

```sh
sudo apt install gstreamer1.0-plugins-good gstreamer1.0-plugins-bad
```

You also need a network at `models/yolov8n.onnx`; see [Models](models.md).

## Run

```sh
cargo tauri dev                                              # while developing
cargo tauri build --config src-tauri/tauri.bundle.conf.json  # an installer with the network inside
```

**WSL** has no access to your camera. Build and run boxcam in Windows itself, or work on the interface
with a simulated camera: `BOXCAM_FAKE_CAMERA=1 cargo tauri dev`.

## Command line

Draws the boxes on one photo and saves it in `output/`:

```sh
cargo run --release -p boxcam-cli -- images/bus.jpg
```

## Tests

The tests build the desktop app, which needs a `dist` folder: run `trunk build` once before.

```sh
cargo test --workspace
cargo clippy --workspace --exclude boxcam-ui --all-targets -- -D warnings
cargo clippy -p boxcam-ui --target wasm32-unknown-unknown -- -D warnings
```

GitHub runs the same checks on Linux, Windows and macOS for every push to `main` and every pull request.

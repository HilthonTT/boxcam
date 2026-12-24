# Architecture

| Path | |
| --- | --- |
| `src/` | The interface (Leptos, compiled to WebAssembly) |
| `src/pages/` | One file per page |
| `src/components/` | What the pages are made of |
| `src/media/` | Camera, frames for the network, following and drawing boxes, recording |
| `src-tauri/` | The desktop app: loads networks, detects, saves files and history |
| `crates/core` | Types and labels that everything shares |
| `crates/vision` | The detector: ONNX reader, neural network and YOLOv8, from scratch |
| `crates/cli` | The command line tool |

## From camera to box

1. `media/camera.rs` opens the camera in the webview.
2. `media/frame.rs` shrinks a frame and hands it to the app as raw pixels.
3. `commands/detection.rs` runs the network and returns what it found.
4. `media/tracks.rs` matches that with the objects that were already there, so boxes glide along.
5. `media/overlay.rs` draws the boxes on every repaint, also in photos and recordings.
6. `media/watcher.rs` decides when something came into view or left, for the history and alerts.

## History on disk

One folder per day in `history` in the app's data folder, such as `history/2026-12-24/`. In it are the
pictures and `log.jsonl`, with one sighting per line. A sighting that goes on is written again with a
later end; the last line counts.

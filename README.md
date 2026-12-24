# boxcam

Computer vision in rust.

## Getting the model

boxcam needs a trained YOLOv8 model at `models/yolov8n.onnx`. It is not in this
repository; export it once with Python:

```sh
python3 -m venv /tmp/yolo && . /tmp/yolo/bin/activate
pip install ultralytics onnx
yolo export model=yolov8n.pt format=onnx imgsz=640
mkdir -p models && mv yolov8n.onnx models/
```

## Running

```sh
cargo run --release -p boxcam-cli -- images/bus.jpg
```

The result is saved in `output/`.

## License

Copyright (c) 2026 Hilthon. Licensed under the GNU Affero General Public
License, version 3 only (AGPL-3.0-only); see [LICENSE](LICENSE).

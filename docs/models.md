# Models

boxcam runs [YOLOv8](https://docs.ultralytics.com/models/yolov8/) networks in the ONNX format. They are
not in this repository. Export one with Python, in a
[virtual environment](https://docs.python.org/3/library/venv.html):

```sh
pip install ultralytics onnx
yolo export model=yolov8n.pt format=onnx imgsz=640
```

Then move `yolov8n.onnx` to the `models` folder.

## More accurate networks

There are five sizes. Install as many as you like, under their own names, and choose one in the
settings. The accuracy is the published mAP on COCO, where higher is better; the work is compared to
Nano.

| File | Name | Accuracy | Work |
| --- | --- | --- | --- |
| `yolov8n.onnx` | Nano | 37.3 | 1× |
| `yolov8s.onnx` | Small | 44.9 | 3.3× |
| `yolov8m.onnx` | Medium | 50.2 | 9× |
| `yolov8l.onnx` | Large | 52.9 | 19× |
| `yolov8x.onnx` | Huge | 53.9 | 30× |

To see how fast they are on your computer:

```sh
cargo run --release -p boxcam-vision --example speed -- models/yolov8n.onnx images/bus.jpg
```

## Where boxcam looks

1. `models` in the app's data folder. If there is no network at all, boxcam shows this path.
2. `models` next to the installed app, for networks that came with the installer.
3. `models` in this repository, while developing.

## Steadier than one frame

The live view follows objects between frames. An object that is already there may be less certain for a
while without disappearing, only changes its kind after three times in a row, and never gets two boxes
with different names.

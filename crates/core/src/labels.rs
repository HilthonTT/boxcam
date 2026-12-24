/// The 80 things in the COCO dataset, in the order the model was trained with.
pub const COCO: [&str; 80] = [
    "person",
    "bicycle",
    "car",
    "motorcycle",
    "airplane",
    "bus",
    "train",
    "truck",
    "boat",
    "traffic light",
    "fire hydrant",
    "stop sign",
    "parking meter",
    "bench",
    "bird",
    "cat",
    "dog",
    "horse",
    "sheep",
    "cow",
    "elephant",
    "bear",
    "zebra",
    "giraffe",
    "backpack",
    "umbrella",
    "handbag",
    "tie",
    "suitcase",
    "frisbee",
    "skis",
    "snowboard",
    "sports ball",
    "kite",
    "baseball bat",
    "baseball glove",
    "skateboard",
    "surfboard",
    "tennis racket",
    "bottle",
    "wine glass",
    "cup",
    "fork",
    "knife",
    "spoon",
    "bowl",
    "banana",
    "apple",
    "sandwich",
    "orange",
    "broccoli",
    "carrot",
    "hot dog",
    "pizza",
    "donut",
    "cake",
    "chair",
    "couch",
    "potted plant",
    "bed",
    "dining table",
    "toilet",
    "tv",
    "laptop",
    "mouse",
    "remote",
    "keyboard",
    "cell phone",
    "microwave",
    "oven",
    "toaster",
    "sink",
    "refrigerator",
    "book",
    "clock",
    "vase",
    "scissors",
    "teddy bear",
    "hair drier",
    "toothbrush",
];

/// Red, green and blue. The same class always gets the same colour.
pub fn color_for(class: usize) -> [u8; 3] {
    match class {
        0 => [0, 255, 128], // person
        1 => [255, 0, 200], // bicycle
        2 => [255, 128, 0], // car
        _ => {
            const OTHERS: [[u8; 3]; 5] = [
                [0, 190, 255],
                [255, 220, 0],
                [255, 110, 110],
                [180, 140, 255],
                [120, 230, 230],
            ];
            OTHERS[class % OTHERS.len()]
        }
    }
}

/// "1 bus", "2 buses", "no people".
pub fn count(class: usize, number: usize) -> String {
    match number {
        0 => format!("no {}", plural(COCO[class])),
        1 => format!("1 {}", COCO[class]),
        _ => format!("{number} {}", plural(COCO[class])),
    }
}

fn plural(name: &str) -> String {
    match name {
        "person" => return "people".into(),
        "mouse" => return "mice".into(),
        "knife" => return "knives".into(),
        "sheep" | "skis" | "scissors" | "broccoli" => return name.into(),
        _ => {}
    }
    if ["s", "ch", "sh", "x"].iter().any(|end| name.ends_with(end)) {
        format!("{name}es")
    } else {
        format!("{name}s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_read_like_english() {
        let say = |name: &str, number| {
            let class = COCO.iter().position(|label| *label == name).unwrap();
            count(class, number)
        };
        assert_eq!(say("person", 1), "1 person");
        assert_eq!(say("person", 0), "no people");
        assert_eq!(say("bus", 2), "2 buses");
        assert_eq!(say("wine glass", 3), "3 wine glasses");
        assert_eq!(say("couch", 2), "2 couches");
        assert_eq!(say("sheep", 2), "2 sheep");
        assert_eq!(say("cup", 2), "2 cups");
    }
}

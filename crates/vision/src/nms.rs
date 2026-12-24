//! "Non-maximum suppression": the network proposes several boxes for each
//! object, so only the most certain one is kept.

use boxcam_core::Detection;

pub fn remove_duplicates(mut found: Vec<Detection>, max_overlap: f32) -> Vec<Detection> {
    found.sort_by(|a, b| b.confidence.total_cmp(&a.confidence));

    let mut kept: Vec<Detection> = Vec::new();

    for candidate in found {
        let duplicate = kept
            .iter()
            .any(|k| k.class == candidate.class && k.area.overlap(&candidate.area) > max_overlap);
        if !duplicate {
            kept.push(candidate);
        }
    }

    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use boxcam_core::Rect;

    fn detection(left: f32, class: usize, confidence: f32) -> Detection {
        let area = Rect {
            left,
            top: 0.0,
            right: left + 10.0,
            bottom: 10.0,
        };
        Detection {
            area,
            class,
            confidence,
        }
    }

    #[test]
    fn keeps_the_most_certain_box_of_each_object() {
        let kept = remove_duplicates(
            vec![
                detection(1.0, 0, 0.6), // duplicate of the next one
                detection(0.0, 0, 0.9),
                detection(0.0, 1, 0.5),  // same place, other class
                detection(50.0, 0, 0.4), // same class, other place
            ],
            0.45,
        );
        let confidences: Vec<f32> = kept.iter().map(|d| d.confidence).collect();
        assert_eq!(confidences, vec![0.9, 0.5, 0.4]);
    }
}

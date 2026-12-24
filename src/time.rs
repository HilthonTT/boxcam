//! Moments and durations as text, the way the system writes them.

use js_sys::{Date, Object, Reflect};
use wasm_bindgen::JsValue;

pub fn now() -> i64 {
    Date::now() as i64
}

fn date(moment: i64) -> Date {
    Date::new(&JsValue::from(moment as f64))
}

fn options(entries: &[(&str, &str)]) -> Object {
    let options = Object::new();
    for (key, value) in entries {
        let _ = Reflect::set(&options, &(*key).into(), &(*value).into());
    }
    options
}

/// Such as "14:05" or "2:05 PM".
pub fn clock(moment: i64) -> String {
    let look = options(&[("hour", "numeric"), ("minute", "2-digit")]);
    date(moment)
        .to_locale_time_string_with_options("default", &look)
        .into()
}

/// Such as "24 December", or "Today".
pub fn day(moment: i64) -> String {
    const DAY: i64 = 24 * 60 * 60 * 1000;
    let whole = |moment| String::from(date(moment).to_date_string());
    if whole(moment) == whole(now()) {
        "Today".into()
    } else if whole(moment) == whole(now() - DAY) {
        "Yesterday".into()
    } else {
        let look = options(&[("weekday", "short"), ("day", "numeric"), ("month", "long")]);
        date(moment).to_locale_date_string("en-GB", &look).into()
    }
}

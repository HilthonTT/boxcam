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

/// The start of a day such as "2026-12-24".
pub fn start_of(day: &str) -> i64 {
    Date::new(&format!("{day}T00:00:00").into()).get_time() as i64
}

/// The start of the hour that a moment is in.
pub fn hour_of(moment: i64) -> i64 {
    let date = date(moment);
    date.set_minutes(0);
    date.set_seconds(0);
    date.set_milliseconds(0);
    date.get_time() as i64
}

/// Such as "45 s", "3 min" or "1 h 20 min".
pub fn length(milliseconds: i64) -> String {
    let seconds = milliseconds.max(0) / 1000;
    match (seconds / 3600, seconds / 60 % 60) {
        (0, 0) => format!("{} s", seconds.max(1)),
        (0, minutes) => format!("{minutes} min"),
        (hours, 0) => format!("{hours} h"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_are_short() {
        assert_eq!(length(300), "1 s");
        assert_eq!(length(59_000), "59 s");
        assert_eq!(length(200_000), "3 min");
        assert_eq!(length(3_600_000), "1 h");
        assert_eq!(length(4_800_000), "1 h 20 min");
    }
}

use leptos::prelude::*;

fn paths(name: &str) -> &'static str {
    match name {
        "fullscreen" => {
            r#"<path d="M4 9V4h5"/><path d="M20 9V4h-5"/><path d="M4 15v5h5"/><path d="M20 15v5h-5"/>"#
        }
        "minimize" => {
            r#"<path d="M9 4v5H4"/><path d="M15 4v5h5"/><path d="M9 20v-5H4"/><path d="M15 20v-5h5"/>"#
        }
        "camera" => {
            r#"<path d="M4 8h3l1.5-2.5h7L17 8h3a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V9a1 1 0 0 1 1-1z"/><circle cx="12" cy="13.5" r="3.5"/>"#
        }
        "refresh" => {
            r#"<path d="M20 11a8 8 0 0 0-14.5-4.5L3 9"/><path d="M3 4v5h5"/><path d="M4 13a8 8 0 0 0 14.5 4.5L21 15"/><path d="M21 20v-5h-5"/>"#
        }
        "photo" => {
            r#"<rect x="3" y="4.5" width="18" height="15" rx="2.5"/><circle cx="8.5" cy="10" r="1.7"/><path d="m4 17.5 5-4.5 3.5 3 3.5-3.5 4.5 4.5"/>"#
        }
        "flip" => {
            r#"<path d="M12 4v16" stroke-dasharray="2 3"/><path d="M8.5 7.5 3.5 16.5h5z"/><path d="M15.5 7.5l5 9h-5z"/>"#
        }
        "history" => {
            r#"<path d="M4 12a8 8 0 1 0 2.6-5.9L4 8.5"/><path d="M4 4v4.5h4.5"/><path d="M12 8v4.2l2.8 1.8"/>"#
        }
        "gallery" => {
            r#"<rect x="4" y="4" width="7" height="7" rx="1.8"/><rect x="13" y="4" width="7" height="7" rx="1.8"/><rect x="4" y="13" width="7" height="7" rx="1.8"/><rect x="13" y="13" width="7" height="7" rx="1.8"/>"#
        }
        "bell" => {
            r#"<path d="M6 10a6 6 0 0 1 12 0c0 5 2 6 2 7H4c0-1 2-2 2-7z"/><path d="M10 20a2.2 2.2 0 0 0 4 0"/>"#
        }
        "search" => r#"<circle cx="11" cy="11" r="6.5"/><path d="m16 16 4.5 4.5"/>"#,
        "left" => r#"<path d="m14.5 5.5-6.5 6.5 6.5 6.5"/>"#,
        "right" => r#"<path d="m9.5 5.5 6.5 6.5-6.5 6.5"/>"#,
        "close" => r#"<path d="m6 6 12 12"/><path d="M18 6 6 18"/>"#,
        "trash" => {
            r#"<path d="M4.5 7h15"/><path d="M9.5 7V4.5h5V7"/><path d="M6.5 7l1 13h9l1-13"/>"#
        }
        "play" => r#"<path d="M8 5.5v13l10.5-6.5z" fill="currentColor"/>"#,
        "settings" => {
            r#"<path d="M4 7h9"/><path d="M19 7h1"/><path d="M4 17h1"/><path d="M11 17h9"/><circle cx="16" cy="7" r="2.7"/><circle cx="8" cy="17" r="2.7"/>"#
        }
        "power" => r#"<path d="M12 3.5v8"/><path d="M7 6.5a7.5 7.5 0 1 0 10 0"/>"#,
        "save" => r#"<path d="M12 3v12"/><path d="m7 10.5 5 5 5-5"/><path d="M4 20.5h16"/>"#,
        "open" => {
            r#"<path d="M3 6.5A1.5 1.5 0 0 1 4.5 5H9l2 2.5h8.5A1.5 1.5 0 0 1 21 9v9.5a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 18.5z"/>"#
        }
        "lock" => {
            r#"<rect x="5" y="11" width="14" height="9.5" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>"#
        }
        _ => "",
    }
}

#[component]
pub fn Icon(name: &'static str, #[prop(default = "h-5 w-5")] class: &'static str) -> impl IntoView {
    view! {
        <svg
            class=class
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.8"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
            inner_html=paths(name)
        ></svg>
    }
}

use boxcam_core::labels::COCO;
use leptos::html::Input;
use leptos::prelude::*;

use crate::app::{Page, Shared};
use crate::components::icons::Icon;
use crate::components::ui::Swatch;

const PAGES: [(Page, &str, &str); 6] = [
    (Page::Live, "camera", "Live camera"),
    (Page::Photo, "photo", "Look at a photo"),
    (Page::History, "history", "History"),
    (Page::Gallery, "gallery", "Photos and recordings"),
    (Page::Alerts, "bell", "Alerts"),
    (Page::Settings, "settings", "Settings"),
];
/// How many kinds of objects to suggest at most.
const MOST: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Entry {
    Page(Page, &'static str, &'static str),
    /// Look for this kind of object in the history.
    Find(usize),
}

fn search(text: &str) -> Vec<Entry> {
    let text = text.trim().to_lowercase();
    let pages = PAGES
        .into_iter()
        .filter(|(_, _, name)| name.to_lowercase().contains(&text))
        .map(|(page, icon, name)| Entry::Page(page, icon, name));
    let objects = (0..COCO.len())
        .filter(|class| !text.is_empty() && COCO[*class].contains(&text))
        .take(MOST)
        .map(Entry::Find);
    pages.chain(objects).collect()
}

/// Goes to any page or finds any object, after Ctrl K.
#[component]
pub fn Palette() -> impl IntoView {
    let shared = Shared::get();
    let open = shared.palette;
    let keys = window_event_listener(leptos::ev::keydown, move |event| {
        if (event.ctrl_key() || event.meta_key()) && event.key().eq_ignore_ascii_case("k") {
            event.prevent_default();
            open.update(|open| *open = !*open);
        }
    });
    on_cleanup(move || keys.remove());
    view! {
        <Show when=move || open.get()>
            <Search/>
        </Show>
    }
}

#[component]
fn Search() -> impl IntoView {
    let shared = Shared::get();
    let text = RwSignal::new(String::new());
    let chosen = RwSignal::new(0usize);
    let entries = Memo::new(move |_| text.with(|text| search(text)));
    let input = NodeRef::<Input>::new();
    Effect::new(move |_| {
        if let Some(input) = input.get() {
            let _ = input.focus();
        }
    });
    let pick = move |entry: Entry| {
        shared.palette.set(false);
        match entry {
            Entry::Page(page, ..) => shared.page.set(page),
            Entry::Find(class) => {
                shared.find.set(Some(class));
                shared.page.set(Page::History);
            }
        }
    };
    let on_key = move |event: web_sys::KeyboardEvent| {
        let last = entries.with_untracked(Vec::len).saturating_sub(1);
        match event.key().as_str() {
            "Escape" => shared.palette.set(false),
            "ArrowDown" => chosen.update(|i| *i = (*i + 1).min(last)),
            "ArrowUp" => chosen.update(|i| *i = i.saturating_sub(1)),
            "Enter" => {
                let i = chosen.get_untracked();
                if let Some(entry) = entries.with_untracked(|all| all.get(i).copied()) {
                    pick(entry);
                }
            }
            _ => return,
        }
        event.prevent_default();
    };
    view! {
        <div
            class="fixed inset-0 z-50 flex justify-center bg-black/60 pt-[14vh]"
            on:click=move |_| shared.palette.set(false)
        >
            <div
                role="dialog"
                aria-label="Search"
                class="rise h-fit w-[34rem] max-w-[calc(100vw-3rem)] overflow-hidden rounded-card bg-surface shadow-[0_24px_80px_rgb(0_0_0/0.6)] ring-1 ring-line"
                on:click=|event| event.stop_propagation()
            >
                <div class="flex items-center gap-3 border-b border-line px-5 text-soft">
                    <Icon name="search"/>
                    <input
                        node_ref=input
                        type="text"
                        aria-label="Search"
                        placeholder="Find an object you saw, or go to a page"
                        class="h-14 flex-1 bg-transparent text-ink outline-none placeholder:text-faint"
                        prop:value=text
                        on:input=move |event| {
                            text.set(event_target_value(&event));
                            chosen.set(0);
                        }
                        on:keydown=on_key
                    />
                </div>
                <ul class="max-h-80 overflow-y-auto p-2">
                    {move || entries.get().into_iter().enumerate().map(|(i, entry)| view! {
                        <li>
                            <button
                                class=move || {
                                    let color = if chosen.get() == i { "bg-raised text-ink" } else { "text-soft" };
                                    format!("flex h-11 w-full items-center gap-3 rounded-xl px-3 text-left text-sm font-medium {color}")
                                }
                                on:mousemove=move |_| if chosen.get_untracked() != i { chosen.set(i) }
                                on:click=move |_| pick(entry)
                            >
                                {match entry {
                                    Entry::Page(_, icon, name) => view! { <Icon name=icon/> {name} }.into_any(),
                                    Entry::Find(class) => view! {
                                        <span class="grid w-5 place-items-center"><Swatch class/></span>
                                        <span class="flex-1 first-letter:uppercase">{COCO[class]}</span>
                                        <span class="text-xs text-faint">"Find in history"</span>
                                    }.into_any(),
                                }}
                            </button>
                        </li>
                    }).collect_view()}
                    <Show when=move || entries.with(Vec::is_empty)>
                        <li class="px-3 py-6 text-center text-sm text-soft">"boxcam doesn't know that kind of object."</li>
                    </Show>
                </ul>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_pages_and_objects() {
        assert_eq!(search("").len(), PAGES.len());
        assert_eq!(search(" Dog "), [Entry::Find(16), Entry::Find(52)]);
        assert!(matches!(search("photo")[0], Entry::Page(Page::Photo, ..)));
        assert!(search("unicorn").is_empty());
    }
}

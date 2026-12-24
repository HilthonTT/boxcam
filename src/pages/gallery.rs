use boxcam_core::messages::Capture;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::app::{Page, Shared};
use crate::components::icons::Icon;
use crate::components::lightbox::Shown;
use crate::components::toasts::toasts;
use crate::components::ui::{BUTTON_PRIMARY, Empty, PageFrame, Segments};
use crate::{ipc, time};

#[derive(Clone, Copy, PartialEq)]
enum Filter {
    All,
    Photos,
    Recordings,
}

impl Filter {
    fn keeps(self, capture: &Capture) -> bool {
        match self {
            Self::All => true,
            Self::Photos => !capture.is_video,
            Self::Recordings => capture.is_video,
        }
    }
}

/// All photos and recordings.
#[component]
pub fn GalleryPage() -> impl IntoView {
    let shared = Shared::get();
    let toasts = toasts();
    let captures = RwSignal::new(None::<Vec<Capture>>);
    let filter = RwSignal::new(Filter::All);
    Effect::new(move |_| {
        // There may be a new one.
        shared.capture.track();
        spawn_local(async move {
            match ipc::list_captures().await {
                Ok(list) => {
                    captures.try_set(Some(list));
                }
                Err(error) => toasts.error(error),
            }
        });
    });
    let remove = Callback::new(move |path: String| {
        spawn_local(async move {
            match ipc::delete_capture(&path).await {
                Ok(()) => {
                    captures.try_update(|all| {
                        if let Some(all) = all {
                            all.retain(|capture| capture.path != path);
                        }
                    });
                }
                Err(error) => toasts.error(error),
            }
        });
    });

    view! {
        <PageFrame title="Gallery" actions=move || view! {
            <Segments
                options=vec![
                    (Filter::All, "All"),
                    (Filter::Photos, "Photos"),
                    (Filter::Recordings, "Recordings"),
                ]
                value=filter
                on_change=Callback::new(move |new| filter.set(new))
            />
        }>
            {move || captures.get().map(|all| {
                let kept: Vec<Capture> =
                    all.into_iter().filter(|capture| filter.get().keeps(capture)).collect();
                if kept.is_empty() {
                    return view! {
                        <Empty
                            icon="gallery"
                            title="Nothing here yet"
                            text="Photos and recordings that you make with the camera end up here."
                        >
                            <button class=BUTTON_PRIMARY on:click=move |_| shared.page.set(Page::Live)>
                                "Go to the camera"
                            </button>
                        </Empty>
                    }.into_any();
                }
                view! {
                    <div class="grid grid-cols-[repeat(auto-fill,minmax(250px,1fr))] gap-4">
                        {kept.into_iter().map(|capture| view! { <Tile capture remove/> }).collect_view()}
                    </div>
                }.into_any()
            })}
        </PageFrame>
    }
}

#[component]
fn Tile(capture: Capture, remove: Callback<String>) -> impl IntoView {
    let shared = Shared::get();
    let toasts = toasts();
    // Deleting takes a second click.
    let sure = RwSignal::new(false);
    let when = format!("{}, {}", time::day(capture.made), time::clock(capture.made));
    let size = size(capture.bytes);
    let is_video = capture.is_video;
    let address = (!is_video).then(|| ipc::address_of(&capture.path));
    let path = StoredValue::new(capture.path);
    let shown = address.clone().map(|address| Shown {
        address,
        title: capture.name,
        text: when.clone(),
    });
    let open = move |_| match shown.clone() {
        Some(shown) => shared.shown.set(Some(shown)),
        None => spawn_local(async move {
            if let Err(error) = ipc::open_capture(&path.get_value()).await {
                toasts.error(error);
            }
        }),
    };
    let reveal = move |_| {
        spawn_local(async move {
            if let Err(error) = ipc::reveal_capture(&path.get_value()).await {
                toasts.error(error);
            }
        });
    };
    view! {
        <article
            class="group overflow-hidden rounded-2xl bg-surface"
            on:mouseleave=move |_| sure.set(false)
        >
            <button
                aria-label=if is_video { "Play the recording" } else { "Show the photo" }
                class="grid aspect-video w-full place-items-center overflow-hidden bg-raised"
                on:click=open
            >
                {match address {
                    Some(address) => view! {
                        <img src=address alt="" loading="lazy" draggable="false" class="h-full w-full object-cover"/>
                    }.into_any(),
                    None => view! {
                        <span class="grid h-14 w-14 place-items-center rounded-full bg-hover"><Icon name="play" class="h-6 w-6"/></span>
                    }.into_any(),
                }}
            </button>
            <div class="flex items-center gap-1 py-2.5 pr-2 pl-4">
                <div class="min-w-0 flex-1">
                    <p class="truncate text-sm font-semibold">{when}</p>
                    <p class="text-[13px] text-soft">{if is_video { "Recording" } else { "Photo" }} ", " {size}</p>
                </div>
                <button
                    title="Show in folder"
                    aria-label="Show in folder"
                    class="grid h-9 w-9 place-items-center rounded-full text-soft transition-colors duration-150 hover:bg-hover hover:text-ink"
                    on:click=reveal
                ><Icon name="open" class="h-[18px] w-[18px]"/></button>
                <button
                    title="Delete"
                    class=move || {
                        let look = if sure.get() { "bg-record px-3 text-bg" } else { "w-9 text-soft hover:bg-hover hover:text-ink" };
                        format!("grid h-9 place-items-center rounded-full text-[13px] font-semibold transition-colors duration-150 {look}")
                    }
                    on:click=move |_| if sure.get_untracked() { remove.run(path.get_value()) } else { sure.set(true) }
                >
                    {move || if sure.get() {
                        "Delete?".into_any()
                    } else {
                        view! { <Icon name="trash" class="h-[18px] w-[18px]"/> }.into_any()
                    }}
                </button>
            </div>
        </article>
    }
}

/// Such as "340 KB" or "12.5 MB".
fn size(bytes: u64) -> String {
    let kilobytes = bytes as f64 / 1000.0;
    if kilobytes < 1000.0 {
        format!("{:.0} KB", kilobytes.max(1.0))
    } else {
        format!("{:.1} MB", kilobytes / 1000.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_readable() {
        assert_eq!(size(12), "1 KB");
        assert_eq!(size(340_400), "340 KB");
        assert_eq!(size(12_500_000), "12.5 MB");
    }
}

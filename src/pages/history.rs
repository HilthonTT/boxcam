use boxcam_core::labels::COCO;
use boxcam_core::messages::Remembered;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::app::Shared;
use crate::components::icons::Icon;
use crate::components::sightings::SightingCard;
use crate::components::timeline::Timeline;
use crate::components::toasts::toasts;
use crate::components::ui::{BUTTON, BUTTON_PRIMARY, Empty, IconButton, PageFrame, Swatch};
use crate::settings::settings;
use crate::{ipc, time};

/// Everything the camera saw, per day or per kind of object.
#[component]
pub fn HistoryPage() -> impl IntoView {
    let shared = Shared::get();
    let settings = settings();
    let toasts = toasts();
    let days = RwSignal::new(Vec::<String>::new());
    // Position in the days, of which the first is the newest.
    let day = RwSignal::new(0usize);
    let seen = RwSignal::new(None::<Vec<Remembered>>);

    // Goes up with every question, because an older answer can come later.
    let round = StoredValue::new(0u32);
    Effect::new(move |_| {
        shared.history.track();
        let (day, find) = (day.get(), shared.find.get());
        round.update_value(|round| *round += 1);
        let this_round = round.get_value();
        spawn_local(async move {
            let answer = async {
                let list = ipc::history_days().await?;
                let seen = match (find, list.get(day)) {
                    (Some(class), _) => ipc::find_sightings(class).await?,
                    (None, Some(day)) => ipc::history_of(day).await?,
                    (None, None) => Vec::new(),
                };
                Ok::<_, String>((list, seen))
            };
            let answer = answer.await;
            if round.try_get_value() != Some(this_round) {
                return;
            }
            match answer {
                Ok((list, new)) => {
                    days.set(list);
                    seen.set(Some(new));
                }
                Err(error) => toasts.error(error),
            }
        });
    });
    let day_name = move || {
        days.with(|days| {
            days.get(day.get())
                .map(|day| time::day(time::start_of(day)))
        })
        .unwrap_or_else(|| "Today".into())
    };

    let header = move || match shared.find.get() {
        Some(class) => view! {
            <button class=BUTTON title="Show all objects" on:click=move |_| shared.find.set(None)>
                <Swatch class/>
                <span class="first-letter:uppercase">{COCO[class]}</span>
                <Icon name="close" class="h-4 w-4 text-soft"/>
            </button>
        }
        .into_any(),
        None => view! {
            <button class=BUTTON on:click=move |_| shared.palette.set(true)>
                <Icon name="search" class="h-4 w-4"/>
                "Find an object"
            </button>
            <div class="flex items-center rounded-full bg-raised">
                <IconButton
                    icon="left"
                    label="Earlier"
                    on_click=Callback::new(move |()| {
                        let last = days.with_untracked(Vec::len).saturating_sub(1);
                        day.update(|day| *day = (*day + 1).min(last));
                    })
                />
                <span class="min-w-28 text-center text-sm font-semibold">{day_name}</span>
                <IconButton
                    icon="right"
                    label="Later"
                    on_click=Callback::new(move |()| day.update(|day| *day = day.saturating_sub(1)))
                />
            </div>
        }
        .into_any(),
    };

    view! {
        <PageFrame title="History" actions=header>
            {move || seen.get().map(|seen| {
                if seen.is_empty() {
                    return if shared.find.get().is_some() {
                        view! {
                            <Empty icon="search" title="Not seen yet" text="This kind of object isn't in your history."/>
                        }.into_any()
                    } else if settings.get().remember {
                        view! {
                            <Empty
                                icon="history"
                                title="Nothing seen yet"
                                text="Turn on the camera, and everything it recognises ends up here."
                            />
                        }.into_any()
                    } else {
                        view! {
                            <Empty
                                icon="history"
                                title="Look back at what the camera saw"
                                text="With history on, boxcam writes down what comes into view, with a picture. It stays on this computer."
                            >
                                <button
                                    class=BUTTON_PRIMARY
                                    on:click=move |_| settings.update(|s| s.remember = true)
                                >"Turn on history"</button>
                            </Empty>
                        }.into_any()
                    };
                }
                let with_day = shared.find.get().is_some();
                view! {
                    {(!with_day).then(|| view! { <Timeline sightings=seen.clone()/> })}
                    <div class="grid grid-cols-[repeat(auto-fill,minmax(210px,1fr))] gap-4">
                        {seen.into_iter().map(|remembered| view! {
                            <SightingCard remembered with_day/>
                        }).collect_view()}
                    </div>
                }.into_any()
            })}
        </PageFrame>
    }
}

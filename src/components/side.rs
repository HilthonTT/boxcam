use boxcam_core::labels::count;
use leptos::prelude::*;

use crate::components::ui::Swatch;
use crate::media::tracks::Group;

/// What is in view. A click on a kind of object singles it out.
#[component]
pub fn InView(
    #[prop(into)] groups: Signal<Vec<Group>>,
    only: RwSignal<Option<usize>>,
    /// What to say when there is nothing in view.
    #[prop(into)]
    nothing: Signal<&'static str>,
) -> impl IntoView {
    // A kind that is singled out stays, or there would be no way back.
    let classes = Memo::new(move |_| {
        let mut classes: Vec<usize> = groups.with(|all| all.iter().map(|g| g.class).collect());
        if let Some(only) = only.get()
            && !classes.contains(&only)
        {
            classes.push(only);
        }
        classes
    });
    let group = move |class| groups.with(|all| all.iter().find(|g| g.class == class).copied());
    view! {
        <section class="flex min-h-0 flex-col rounded-card bg-surface p-2">
            <h2 class="px-3 pt-2.5 pb-2 text-sm font-semibold">"In view"</h2>
            <div class="min-h-0 overflow-y-auto">
                <Show
                    when=move || !classes.get().is_empty()
                    fallback=move || view! { <p class="px-3 pb-3 text-sm text-soft">{nothing}</p> }
                >
                    <For each=move || classes.get() key=|class| *class let:class>
                        <button
                            title=move || if only.get() == Some(class) { "Show everything again" } else { "Show only this" }
                            aria-pressed=move || (only.get() == Some(class)).to_string()
                            class=move || {
                                let look = match only.get() {
                                    Some(only) if only == class => "bg-raised",
                                    Some(_) => "opacity-50 hover:bg-raised",
                                    None => "hover:bg-raised",
                                };
                                format!("rise flex h-11 w-full items-center gap-3 rounded-xl px-3 text-left text-[15px] font-medium transition-colors duration-150 {look}")
                            }
                            on:click=move |_| only.update(|only| {
                                *only = if *only == Some(class) { None } else { Some(class) };
                            })
                        >
                            <Swatch class/>
                            <span class="flex-1 first-letter:uppercase">
                                {move || count(class, group(class).map_or(0, |g| g.count))}
                            </span>
                            <span class="text-sm tabular-nums text-faint">
                                {move || group(class).map(|g| format!("{:.0}%", g.confidence * 100.0))}
                            </span>
                        </button>
                    </For>
                </Show>
            </div>
        </section>
    }
}

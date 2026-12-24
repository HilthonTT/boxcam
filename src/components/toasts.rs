use std::time::Duration;

use leptos::prelude::*;

const SHOWN_FOR: Duration = Duration::from_secs(6);

/// Messages about what went wrong, each with its own number.
#[derive(Clone, Copy)]
pub struct Toasts {
    list: RwSignal<Vec<(u64, String)>>,
    last: StoredValue<u64>,
}

impl Toasts {
    pub fn provide() {
        provide_context(Self {
            list: RwSignal::new(Vec::new()),
            last: StoredValue::new(0),
        });
    }

    pub fn error(&self, message: impl Into<String>) {
        self.last.update_value(|last| *last += 1);
        let id = self.last.get_value();
        let toasts = *self;
        self.list.update(|list| {
            list.push((id, message.into()));
            if list.len() > 3 {
                list.remove(0);
            }
        });
        set_timeout(move || toasts.dismiss(id), SHOWN_FOR);
    }

    fn dismiss(&self, id: u64) {
        self.list.update(|list| list.retain(|toast| toast.0 != id));
    }
}

pub fn toasts() -> Toasts {
    expect_context()
}

#[component]
pub fn ToastHost() -> impl IntoView {
    let toasts = toasts();
    view! {
        <div
            class="pointer-events-none fixed top-5 left-1/2 z-50 flex w-[28rem] max-w-[calc(100vw-2.5rem)] -translate-x-1/2 flex-col gap-2"
            role="alert"
        >
            <For each=move || toasts.list.get() key=|toast| toast.0 let:toast>
                <button
                    class="rise pointer-events-auto rounded-2xl bg-raised px-5 py-3.5 shadow-[0_12px_40px_rgb(0_0_0/0.5)] ring-1 ring-record/50 text-left text-sm wrap-anywhere"
                    title="Dismiss"
                    on:click=move |_| toasts.dismiss(toast.0)
                >{toast.1.clone()}</button>
            </For>
        </div>
    }
}

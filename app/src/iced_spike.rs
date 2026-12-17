//! Small Iced experiment using the production `negs-app` model.
//!
//! This binary deliberately has only one screen. Its purpose is to prove that
//! the model's Host boundary and Picture pixels can be driven by Iced before
//! any production GPUI code is replaced.

use std::collections::VecDeque;
use std::env;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use iced::widget::{button, column, container, image, row, text};
use iced::{Element, Subscription, Task, Theme};
use negs_app::host::{self, Host, ModelTask, TimedModelTask};
use negs_app::model::Model;
use negs_app::session::Preferences;

#[derive(Default)]
struct Queue {
    tasks: Mutex<VecDeque<ModelTask>>,
}

impl Queue {
    fn drain(&self) -> Vec<ModelTask> {
        let mut tasks = self.tasks.lock().expect("Iced host queue poisoned");
        tasks.drain(..).collect()
    }
}

impl Host for Queue {
    fn post(&self, task: ModelTask) {
        self.tasks.lock().expect("Iced host queue poisoned").push_back(task);
    }

    fn after(&self, _delay: Duration, _task: TimedModelTask) {
        // The first spike only needs immediate model callbacks. Timers will be
        // mapped to Iced subscriptions once the canvas seam is validated.
    }
}

struct Spike {
    model: Model,
    queue: Arc<Queue>,
    image: Option<image::Handle>,
    image_id: Option<u64>,
    source: Option<PathBuf>,
}

#[derive(Debug, Clone)]
enum Message {
    Tick,
    Open,
}

fn init() -> (Spike, Task<Message>) {
    let queue = Arc::new(Queue::default());
    host::register(queue.clone());
    let mut model = Model::new(Preferences::load());
    model.launch();
    let source = env::args_os().nth(1).map(PathBuf::from);
    if let Some(path) = &source {
        model.open(path);
    }
    (Spike { model, queue, image: None, image_id: None, source }, Task::none())
}

fn update(spike: &mut Spike, message: Message) -> Task<Message> {
    match message {
        Message::Open => {
            if let Some(path) = spike.source.clone() {
                spike.model.open(&path);
            }
        }
        Message::Tick => {
            for task in spike.queue.drain() {
                task(&mut spike.model);
            }
            if let Some(picture) = spike.model.image.as_ref()
                && spike.image_id != Some(picture.id)
            {
                picture.with_pixels(|pixels| {
                    spike.image = Some(image::Handle::from_rgba(picture.width, picture.height, pixels.to_vec()));
                    spike.image_id = Some(picture.id);
                });
            }
        }
    }
    Task::none()
}

fn subscription(_spike: &Spike) -> Subscription<Message> {
    iced::time::every(Duration::from_millis(33)).map(|_| Message::Tick)
}

fn view(spike: &Spike) -> Element<'_, Message> {
    let canvas: Element<'_, Message> = match &spike.image {
        Some(handle) => image(handle.clone()).width(iced::Length::Fill).height(iced::Length::Fill).into(),
        None => container(text("Waiting for negs-app to render a photograph…")).center_x(iced::Length::Fill).center_y(iced::Length::Fill).into(),
    };
    let controls = row![
        button("Open argument").on_press(Message::Open),
        text(spike.model.status.clone()),
    ]
    .spacing(12);
    column![controls, canvas].spacing(8).padding(12).into()
}

fn main() -> iced::Result {
    iced::application("Negs — Iced spike", update, view)
        .subscription(subscription)
        .theme(|_| Theme::Dark)
        .run_with(init)
}

use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Publish,
    Comment,
    Login,
    Upload,
}

impl Event {
    pub fn name(self) -> &'static str {
        match self {
            Self::Publish => "on_publish",
            Self::Comment => "on_comment",
            Self::Login => "on_login",
            Self::Upload => "on_upload",
        }
    }
}

type Callback = fn(Event);

fn callbacks() -> &'static Mutex<Vec<Callback>> {
    static CALLBACKS: OnceLock<Mutex<Vec<Callback>>> = OnceLock::new();
    CALLBACKS.get_or_init(|| Mutex::new(Vec::new()))
}

fn fired() -> &'static Mutex<Vec<&'static str>> {
    static FIRED: OnceLock<Mutex<Vec<&'static str>>> = OnceLock::new();
    FIRED.get_or_init(|| Mutex::new(Vec::new()))
}

pub fn register(callback: Callback) {
    callbacks().lock().expect("hooks").push(callback);
}

pub fn fire(event: Event) {
    fired().lock().expect("hooks").push(event.name());
    let list = callbacks().lock().expect("hooks").clone();
    for callback in list {
        callback(event);
    }
}

pub fn recent() -> Vec<&'static str> {
    fired().lock().expect("hooks").clone()
}

pub fn register_core() {
    register(|event| {
        tracing::debug!(hook = event.name(), "core hook");
    });
}

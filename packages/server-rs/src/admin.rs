pub mod logs {
    use std::collections::VecDeque;
    use std::fmt;
    use std::sync::{Arc, Mutex};

    use tracing::field::{Field, Visit};
    use tracing::{Event, Subscriber};
    use tracing_subscriber::layer::{Context, Layer};

    pub const DEFAULT_LOG_CAPACITY: usize = 200;

    #[derive(Clone)]
    pub struct LogStore {
        capacity: usize,
        entries: Arc<Mutex<VecDeque<String>>>,
    }

    impl LogStore {
        pub fn new(capacity: usize) -> Self {
            Self {
                capacity,
                entries: Arc::new(Mutex::new(VecDeque::with_capacity(capacity))),
            }
        }

        pub fn push(&self, entry: String) {
            if let Ok(mut entries) = self.entries.lock() {
                if self.capacity == 0 {
                    return;
                }
                if entries.len() == self.capacity {
                    entries.pop_front();
                }
                entries.push_back(entry);
            }
        }
    }

    #[derive(Clone, Default)]
    pub struct LogCollectorLayer {
        store: Option<LogStore>,
    }

    impl LogCollectorLayer {
        pub fn new(store: LogStore) -> Self {
            Self { store: Some(store) }
        }
    }

    #[derive(Default)]
    struct MessageVisitor {
        message: String,
    }

    impl Visit for MessageVisitor {
        fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
            if field.name() == "message" {
                self.message = format!("{value:?}");
            }
        }

        fn record_str(&mut self, field: &Field, value: &str) {
            if field.name() == "message" {
                self.message = value.to_owned();
            }
        }
    }

    impl<S: Subscriber> Layer<S> for LogCollectorLayer {
        fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
            let Some(store) = &self.store else {
                return;
            };
            let mut visitor = MessageVisitor::default();
            event.record(&mut visitor);
            if visitor.message.is_empty() {
                return;
            }
            store.push(format!("{} {}", event.metadata().level(), visitor.message));
        }
    }
}

pub async fn spawn_admin_server(
    _state: crate::state::AppState,
    _log_store: logs::LogStore,
) -> Result<(), String> {
    Ok(())
}

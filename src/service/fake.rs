use super::{AuditLog, Storage};
use crate::LogData;
use std::collections::{HashMap, HashSet};

impl AuditLog {
    /// Create an in-memory recorder to install with `app.swap(AuditLog::fake())`.
    ///
    /// Its assertions panic when they fail, naming the event and listing the recorded events.
    pub fn fake() -> Self {
        Self {
            storage: Storage::Fake(Default::default()),
        }
    }

    /// Assert that this event was never recorded.
    #[track_caller]
    pub fn assert_not_recorded(&self, event: &str) -> &Self {
        self.assert_recorded_times(event, 0)
    }

    /// Assert that no record for this event matches the predicate.
    #[track_caller]
    pub fn assert_not_recorded_where(
        &self,
        event: &str,
        predicate: impl Fn(&LogData) -> bool,
    ) -> &Self {
        let logs = self.recorded();
        assert!(
            !logs.iter().any(|log| log.event == event && predicate(log)),
            "unexpected matching record for event {event:?}; recorded events: {:?}",
            event_names(&logs),
        );
        self
    }

    /// Assert that the fake has no recorded events.
    #[track_caller]
    pub fn assert_nothing_recorded(&self) -> &Self {
        let logs = self.recorded();
        assert!(
            logs.is_empty(),
            "expected no audit logs; recorded events: {:?}",
            event_names(&logs)
        );
        self
    }

    /// Assert that this event was recorded at least once.
    #[track_caller]
    pub fn assert_recorded(&self, event: &str) -> &Self {
        self.assert_recorded_where(event, |_| true)
    }

    /// Assert that all named events share at least one correlation ID.
    #[track_caller]
    pub fn assert_recorded_in_correlation(&self, events: &[&str]) -> &Self {
        let logs = self.recorded();
        assert!(
            !events.is_empty(),
            "expected at least one event for correlation; recorded events: {:?}",
            event_names(&logs)
        );
        let mut groups = HashMap::new();
        for log in &logs {
            if let Some(id) = &log.correlation_id {
                groups
                    .entry(id)
                    .or_insert_with(HashSet::new)
                    .insert(log.event.as_str());
            }
        }
        assert!(
            groups
                .values()
                .any(|group| events.iter().all(|event| group.contains(event))),
            "expected events {events:?} to share a correlation ID; recorded events: {:?}",
            event_names(&logs),
        );
        self
    }

    /// Assert that this event was recorded exactly the expected number of times.
    #[track_caller]
    pub fn assert_recorded_times(&self, event: &str, expected: usize) -> &Self {
        let logs = self.recorded();
        let actual = logs.iter().filter(|log| log.event == event).count();
        assert_eq!(
            actual,
            expected,
            "expected event {event:?} {expected} time(s), recorded {actual}; recorded events: {:?}",
            event_names(&logs)
        );
        self
    }

    /// Assert that at least one record for this event matches the predicate.
    #[track_caller]
    pub fn assert_recorded_where(
        &self,
        event: &str,
        predicate: impl Fn(&LogData) -> bool,
    ) -> &Self {
        let logs = self.recorded();
        assert!(
            logs.iter().any(|log| log.event == event && predicate(log)),
            "expected a matching record for event {event:?}; recorded events: {:?}",
            event_names(&logs),
        );
        self
    }

    /// Return a snapshot of all events in recording order.
    ///
    /// # Panics
    ///
    /// Panics with `AuditLog is not faked` on the database service, as do all fake assertions.
    #[track_caller]
    pub fn recorded(&self) -> Vec<LogData> {
        let Storage::Fake(recorded) = &self.storage else {
            panic!("AuditLog is not faked");
        };
        recorded.lock().unwrap().clone()
    }
}

fn event_names(logs: &[LogData]) -> Vec<&str> {
    logs.iter().map(|log| log.event.as_str()).collect()
}

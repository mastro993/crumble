//! Debug builds only: a Suggestion for an invented Event starting now, to try the notification
//! and both its clicks without a real meeting.

use crate::crumble::Crumble;
use chrono::TimeDelta;
use crumble_calendar::suggestions::key;
use crumble_eventkit::{Event, Join, When};
use crumble_notify::Suggestion;
use rune::Tx;

impl Crumble {
    /// Posts a Suggestion for an invented "Sample meeting" starting now. The Settings switch
    /// does not gate it, as it exists to try the banner.
    pub fn suggest_sample(&mut self, tx: &mut Tx) {
        let now: chrono::DateTime<chrono::Local> = tx.wall_time().into();
        let sample = Event {
            id: format!("sample-{}", now.timestamp()),
            series_uid: None,
            occurrence: None,
            calendar_id: "sample".to_owned(),
            title: "Sample meeting".to_owned(),
            when: When::Timed {
                start: now,
                end: now + TimeDelta::minutes(30),
            },
            location: None,
            description: None,
            join: Some(Join {
                url: "https://meet.example.com/sample".to_owned(),
                service: "Google Meet",
            }),
            participants: Vec::new(),
        };
        let suggestion = Suggestion {
            key: key(&sample),
            title: sample.title.clone(),
        };
        self.suggestions.sample = Some(sample);
        self.post_suggestions(vec![suggestion]);
    }
}

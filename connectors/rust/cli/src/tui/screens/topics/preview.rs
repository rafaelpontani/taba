//! The strip of charts under the list of topics: the three charts of the selected queue or stream side by side, fed
//! by the same reading as the charts dialog (`GET /stats/topics/{name}`, or `GET /topics/{name}/partitions` of a
//! stream), once per sampling interval, only while the list is what is shown. What was sampled of the topics selected lately is kept, so coming back to one does not start
//! its charts over.

use crate::tui::model::{Model, TopicMonitor, TopicTab};

use super::monitor::no_charts;
use super::selected;

/// How many topics keep their samples.
pub const MAX: usize = 8;

/// The strip of the selected topic; none for a topic without charts (a distributor), or when nothing is selected.
pub fn current(m: &Model) -> Option<&TopicMonitor> {
    let topic = selected(m)?;
    no_charts(topic.kind_of()).is_none().then_some(())?;
    m.topics.previews.iter().find(|p| p.name == topic.name)
}

/// Makes sure the selected topic has its strip, and that it is the most recent one.
pub fn prepare(m: &mut Model) {
    let Some(topic) = selected(m) else { return };
    let kind = topic.kind_of();
    if no_charts(kind).is_some() {
        return;
    }
    let previews = &mut m.topics.previews;
    // A name deleted and created again as another type starts over.
    previews.retain(|p| p.name != topic.name || p.kind == kind);
    match previews.iter().position(|p| p.name == topic.name) {
        Some(at) => {
            let kept = previews.remove(at);
            previews.push(kept);
        }
        None => previews.push(TopicMonitor::new(
            topic.name,
            TopicTab::Charts,
            kind,
            topic.dead_letter,
        )),
    }
    if previews.len() > MAX {
        previews.remove(0);
    }
}

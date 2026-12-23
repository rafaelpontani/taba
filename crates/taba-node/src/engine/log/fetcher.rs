//! Replication by fetch (doc 53, STR-05): each replica asks each primary, in one long-polling call, for what the
//! partitions it follows there have after its offsets. The primary answers at once when something is new, or after
//! `stream.fetch.wait`; each answer also carries the confirmed end and the groups' offsets. One task per primary,
//! started when this node follows something there and ended when it no longer does (a ring change).

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Duration;

use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use super::{FetchItem, FetchReply, FetchRequest, Streams};
use crate::core::topic::TopicDefinition;

/// How long a fetcher waits after a failed call before asking again.
const RETRY: Duration = Duration::from_millis(200);
/// How often the supervisor looks again for primaries to follow, besides the ring changes.
const RESCAN: Duration = Duration::from_secs(1);

/// A partition this node follows on some primary.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Followed {
    topic: String,
    topic_id: String,
    partition: u32,
}

impl Streams {
    /// The partitions of the streams of `topics` that this node replicates, grouped by their primary.
    fn followed(&self, topics: &[Arc<TopicDefinition>]) -> BTreeMap<String, Vec<Followed>> {
        let me = self.node_id();
        let mut out: BTreeMap<String, Vec<Followed>> = BTreeMap::new();
        for definition in topics {
            let Some(spec) = definition.stream() else {
                continue;
            };
            for partition in 0..spec.partitions {
                let owners = self.owners(&definition.id, partition);
                let Some((primary, replicas)) = owners.split_first() else {
                    continue;
                };
                if *primary != me && replicas.contains(&me) {
                    out.entry(primary.clone()).or_default().push(Followed {
                        topic: definition.name.clone(),
                        topic_id: definition.id.clone(),
                        partition,
                    });
                }
            }
        }
        out
    }

    /// Takes over, in the background, the partitions this node leads now and has not taken over yet, so the first
    /// publication after a ring change does not wait for it.
    fn take_over_led(self: &Arc<Self>, topics: &[Arc<TopicDefinition>]) {
        let me = self.node_id();
        for definition in topics {
            let Some(spec) = definition.stream() else {
                continue;
            };
            for partition in 0..spec.partitions {
                if self.primary_of(&definition.id, partition).as_deref() != Some(me.as_str()) {
                    continue;
                }
                let ready = self
                    .local(&definition.id, partition)
                    .is_some_and(|p| p.lock().ready);
                if ready {
                    continue;
                }
                let this = Arc::clone(self);
                let (name, id) = (definition.name.clone(), definition.id.clone());
                tokio::spawn(async move {
                    if let Ok(led) = this.open(&name, &id, partition) {
                        let _ = this.ensure_ready(&led).await;
                    }
                });
            }
        }
    }

    /// The fetch items of the partitions followed on one primary: each from the end of the log here.
    fn fetch_items(&self, followed: &[Followed]) -> Vec<FetchItem> {
        followed
            .iter()
            .filter_map(|f| {
                let partition = self.open(&f.topic, &f.topic_id, f.partition).ok()?;
                Some(FetchItem {
                    topic: f.topic.clone(),
                    topic_id: f.topic_id.clone(),
                    partition: f.partition,
                    offset: partition.log.end_offset(),
                    epoch: partition.log.latest_epoch().map(|(e, _)| e),
                    committed: partition.committed(),
                    groups_version: Some(partition.lock().groups.version()),
                })
            })
            .collect()
    }

    /// The primary's side of a fetch: waits up to `wait_ms` (capped by `stream.fetch.wait`) for something new on
    /// any partition, then answers every item.
    pub async fn serve_fetch_request(&self, request: FetchRequest) -> FetchReply {
        let max_bytes = request
            .max_bytes
            .clamp(1, self.rules.fetch_max_bytes.max(1));
        if request.catch_up {
            return FetchReply {
                items: request
                    .items
                    .iter()
                    .map(|item| self.serve_catch_up(item, max_bytes))
                    .collect(),
            };
        }
        // A partition this node leads is taken over before it serves the replicas.
        for item in &request.items {
            if self.primary_of(&item.topic_id, item.partition).as_deref()
                == Some(self.node_id().as_str())
                && let Ok(led) = self.open(&item.topic, &item.topic_id, item.partition)
            {
                let _ = self.ensure_ready(&led).await;
            }
        }
        let wait = Duration::from_millis(request.wait_ms).min(self.rules.fetch_wait);
        // What the replica already has counts before the wait: a publication waiting for the quorum must not wait
        // for this fetch's own wait.
        for item in &request.items {
            self.note_follower(&request.follower, item);
        }
        if !self.fetch_ready(&request.items) {
            self.wait_fetch(&request.items, Instant::now() + wait).await;
        }
        FetchReply {
            items: request
                .items
                .iter()
                .map(|item| self.serve_fetch(&request.follower, item, max_bytes))
                .collect(),
        }
    }

    /// Follows every primary this node replicates something on, until `cancel`. `topics` gives the stream topics of
    /// the table; [`Streams::ring_changed`] wakes it when the ring changes.
    pub async fn run_fetchers(
        self: Arc<Self>,
        topics: Arc<dyn Fn() -> Vec<Arc<TopicDefinition>> + Send + Sync>,
        cancel: CancellationToken,
    ) {
        // The internal stream is not in the topic registry.
        let topics: Arc<dyn Fn() -> Vec<Arc<TopicDefinition>> + Send + Sync> = {
            let this = Arc::clone(&self);
            let internal = super::internal_definition();
            Arc::new(move || {
                let mut all = topics();
                if this.internal_on() {
                    all.push(Arc::clone(&internal));
                }
                all
            })
        };
        let mut running: HashMap<String, (tokio::task::JoinHandle<()>, CancellationToken)> =
            HashMap::new();
        loop {
            let followed = self.followed(&topics());
            running.retain(|primary, (handle, stop)| {
                let keep = followed.contains_key(primary) && !handle.is_finished();
                if !keep {
                    stop.cancel();
                }
                keep
            });
            for primary in followed.keys() {
                if running.contains_key(primary) {
                    continue;
                }
                let stop = cancel.child_token();
                let task = tokio::spawn(Arc::clone(&self).fetch_from(
                    primary.clone(),
                    Arc::clone(&topics),
                    stop.clone(),
                ));
                running.insert(primary.clone(), (task, stop));
            }
            // Every node follows the internal stream from its first use on.
            if !self.internal_on() {
                let this = Arc::clone(&self);
                tokio::spawn(async move { this.follow_internal().await });
            }
            self.reconcile();
            self.take_over_led(&topics());
            self.cleanup_unowned().await;
            tokio::select! {
                () = cancel.cancelled() => break,
                () = self.ring.notified() => {}
                () = tokio::time::sleep(RESCAN) => {}
            }
        }
        for (_, (handle, stop)) in running {
            stop.cancel();
            let _ = handle.await;
        }
    }

    /// One primary's fetch loop: asks, applies, asks again.
    async fn fetch_from(
        self: Arc<Self>,
        primary: String,
        topics: Arc<dyn Fn() -> Vec<Arc<TopicDefinition>> + Send + Sync>,
        stop: CancellationToken,
    ) {
        let Some(remote) = self.remote() else {
            return;
        };
        let me = self.node_id();
        loop {
            if stop.is_cancelled() {
                return;
            }
            let followed = self
                .followed(&topics())
                .remove(&primary)
                .unwrap_or_default();
            if followed.is_empty() {
                return;
            }
            let items = self.fetch_items(&followed);
            let request = FetchRequest {
                follower: me.clone(),
                items,
                max_bytes: self.rules.fetch_max_bytes,
                wait_ms: u64::try_from(self.rules.fetch_wait.as_millis()).unwrap_or(u64::MAX),
                catch_up: false,
            };
            let reply = tokio::select! {
                () = stop.cancelled() => return,
                reply = remote.fetch(primary.clone(), request) => reply,
            };
            match reply {
                Ok(reply) => {
                    let mut failed = false;
                    for (fetched, f) in reply.items.iter().zip(&followed) {
                        if fetched.error.is_some() {
                            failed = true;
                            continue;
                        }
                        let quiet = fetched.batches.is_empty()
                            && fetched.truncate_to.is_none()
                            && fetched.reset_to.is_none();
                        let applied = if quiet {
                            // Only the confirmed end and the offsets move: no disk work.
                            self.apply_fetch(&f.topic, fetched).is_ok()
                        } else {
                            let this = Arc::clone(&self);
                            let (topic, fetched) = (f.topic.clone(), fetched.clone());
                            // The disk work leaves the runtime's threads.
                            matches!(
                                tokio::task::spawn_blocking(
                                    move || this.apply_fetch(&topic, &fetched)
                                )
                                .await,
                                Ok(Ok(_))
                            )
                        };
                        if !applied {
                            failed = true;
                        }
                    }
                    if failed {
                        tokio::select! {
                            () = stop.cancelled() => return,
                            () = tokio::time::sleep(RETRY) => {}
                        }
                    }
                }
                Err(e) => {
                    tracing::debug!(primary = %primary, error = %e, "stream fetch failed");
                    tokio::select! {
                        () = stop.cancelled() => return,
                        () = tokio::time::sleep(RETRY) => {}
                    }
                }
            }
        }
    }
}

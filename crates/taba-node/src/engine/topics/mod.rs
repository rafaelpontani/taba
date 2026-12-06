//! The node's topic registry (doc 02, section 3.3): every definition stays in memory and is
//! written to disk before taking effect. In `mode=development` the node is the whole cluster, so
//! the "register + commit" boils down to writing and applying here; in the cluster, this registry
//! becomes the side that receives the commit.
//!
//! The dead-letter queue has no definition of its own: it is derived from the source queue, and for
//! that reason it is neither stored nor kept, only built on read (doc 13, section 12.10).

mod list;
mod rules;

/// A volatile queue and what the idleness clock needs from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VolatileQueue {
    pub name: String,
    pub id: String,
    pub created_ms: u64,
    pub idle_timeout_secs: u64,
}

use std::collections::BTreeMap;
use std::future::Future;
use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock, RwLock, RwLockReadGuard, RwLockWriteGuard};

use serde_json::{Value, json};

pub use list::ListResult;
pub use rules::{
    CreateTopic, Kind, ListQuery, Patch, PutOutcome, PutPlan, Recreate, StreamOptions, TopicRules,
    UpdateTopic,
};

use crate::core::clock::Clock;
use crate::core::error::{ErrorCode, TabaError};
use crate::core::id;
use crate::core::routing::{self, Destination, Routing, Target};
use crate::core::topic::{
    CleanupPolicy, QueueSpec, Spec, StreamSpec, TopicDefinition, dead_letter_id,
};
use crate::core::validation;
use crate::storage::topics::TopicStore;

/// A topic as the API shows it: the definition plus what is derived from it. The definition is shared
/// with the topic table (`Arc`): a view costs no copy of it, and each publication asks for one.
#[derive(Debug, Clone)]
pub struct TopicView {
    pub definition: Arc<TopicDefinition>,
    /// `Some(queue)` when it is the dead-letter of `queue`.
    pub dead_letter_of: Option<String>,
    /// `maxMessageBytes`, `ttl` and `maxDeliveries` in force, with the default applied.
    effective: Option<[u64; 3]>,
}

impl TopicView {
    /// `maxMessageBytes` in force; `None` on a distributor.
    pub fn max_message_bytes(&self) -> Option<u64> {
        self.effective.map(|e| e[0])
    }

    /// `maxDeliveries` in force; `None` on a distributor.
    pub fn max_deliveries(&self) -> Option<u64> {
        self.effective.map(|e| e[2])
    }

    /// `ttl` in force, in seconds; `None` on a distributor.
    pub fn ttl_secs(&self) -> Option<u64> {
        self.effective.map(|e| e[1])
    }

    /// The API's `Topic` (doc 06a, "DTOs").
    pub fn to_json(&self) -> Value {
        let mut json = self.definition.to_json();
        if let (Some([bytes, ttl, deliveries]), Some(object)) =
            (self.effective, json.as_object_mut())
        {
            let effective = if self.definition.stream().is_some() {
                json!({ "maxMessageBytes": bytes, "ttl": ttl })
            } else {
                json!({ "maxMessageBytes": bytes, "ttl": ttl, "maxDeliveries": deliveries })
            };
            object.insert("effective".into(), effective);
        }
        if let (Some(source), Some(object)) = (&self.dead_letter_of, json.as_object_mut()) {
            object.insert("deadLetter".into(), json!(true));
            object.insert("source".into(), json!(source));
        }
        json
    }
}

/// A change to the topic table, as the cluster propagates it to **all** nodes (doc 02, 3.3).
#[derive(Debug, Clone)]
pub enum TopicChange {
    Create(TopicDefinition),
    Update(TopicDefinition),
    Delete {
        name: String,
        id: String,
        /// Only the managing node of a volatile queue: the `id` the topic must have.
        expected_id: Option<String>,
    },
}

/// Who propagates a change to the other nodes before it takes effect (register + commit with
/// confirmation from all). At the end, the change has already been applied **on this node** too, through the commit.
pub trait TopicReplicator: Send + Sync + 'static {
    fn replicate(
        &self,
        change: TopicChange,
    ) -> Pin<Box<dyn Future<Output = Result<(), TabaError>> + Send + '_>>;

    /// A `PUT`: the definition's owner decides, from its own table and under the definition's lock, whether to
    /// create, change, recreate or leave the topic as it is ([`Topics::plan_put`]), and propagates it. At the end
    /// the result already applies on this node too.
    fn put(
        &self,
        desired: TopicDefinition,
        recreate: Recreate,
        expected_id: Option<String>,
    ) -> Pin<Box<dyn Future<Output = Result<PutOutcome, TabaError>> + Send + '_>>;

    /// Adds and removes exact targets of a distributor: the owner of the definition applies the change to the targets
    /// it has, under the definition's lock, so two changes at the same time never lose one another (RMQ-17). At the end
    /// the result already applies on this node too.
    fn targets(
        &self,
        name: String,
        add: Vec<Target>,
        remove: Vec<Target>,
    ) -> Pin<Box<dyn Future<Output = Result<(), TabaError>> + Send + '_>>;
}

/// What changed in this node's topic table (the commit of a creation, change or removal).
#[derive(Debug, Clone)]
pub enum TopicEvent {
    Saved(TopicDefinition),
    Deleted { name: String, id: String },
}

/// Who follows the table's changes (the S3 backup). Never waits or fails.
pub type TopicHook = Arc<dyn Fn(&TopicEvent) + Send + Sync>;

pub struct Topics {
    rules: TopicRules,
    store: Arc<dyn TopicStore>,
    clock: Arc<dyn Clock>,
    map: RwLock<BTreeMap<String, Arc<TopicDefinition>>>,
    /// One change at a time: validates, writes to disk and only then applies in memory.
    writer: tokio::sync::Mutex<()>,
    removed_hooks: Mutex<Vec<RemovedHook>>,
    event_hooks: Mutex<Vec<TopicHook>>,
    /// In the cluster: the propagation to all nodes.
    replicator: OnceLock<Arc<dyn TopicReplicator>>,
}

/// Called after a queue is removed, with its name and its dead-letter's.
pub type RemovedHook = Arc<dyn Fn(&[String]) + Send + Sync>;

fn field_error(code: ErrorCode, field: &str, message: &str) -> TabaError {
    TabaError::new(code, message).with_detail(field, code, message)
}

/// Ensures the field in `details` on an error of a validation that only brings the code.
fn with_field(error: TabaError, field: &str) -> TabaError {
    if error.details.is_empty() {
        let (code, message) = (error.code, error.message.clone());
        error.with_detail(field, code, message)
    } else {
        error
    }
}

fn not_applicable(field: &str, what: &str) -> TabaError {
    field_error(
        ErrorCode::ValidationNotApplicable,
        field,
        &format!("`{field}` does not apply to {what}."),
    )
}

fn out_of_range(field: &str, message: &str) -> TabaError {
    field_error(ErrorCode::ValidationOutOfRange, field, message)
}

/// Does following the distributor targets from `from` reach `to`?
fn leads_to(map: &BTreeMap<String, Arc<TopicDefinition>>, from: &str, to: &str) -> bool {
    let mut pending = vec![from.to_owned()];
    let mut seen = std::collections::BTreeSet::new();
    while let Some(name) = pending.pop() {
        if name == to {
            return true;
        }
        if !seen.insert(name.clone()) {
            continue;
        }
        if let Some(targets) = map.get(&name).and_then(|d| d.targets()) {
            for target in targets {
                if let Destination::Distributor(next) = &target.destination {
                    pending.push(next.clone());
                }
            }
        }
    }
    false
}

/// The fields that cannot change in place and differ: `(field, current, requested)`.
fn immutable_differences(
    current: &TopicDefinition,
    desired: &TopicDefinition,
) -> Vec<(&'static str, String, String)> {
    let mut out = Vec::new();
    if current.type_name() != desired.type_name() {
        out.push((
            "type",
            current.type_name().to_owned(),
            desired.type_name().to_owned(),
        ));
        return out;
    }
    if let (Some(now), Some(wanted)) = (current.stream(), desired.stream())
        && now.cleanup != wanted.cleanup
    {
        out.push((
            "cleanupPolicy",
            now.cleanup.as_str().to_owned(),
            wanted.cleanup.as_str().to_owned(),
        ));
    }
    if let (Some(now), Some(wanted)) = (current.queue(), desired.queue()) {
        if now.fifo != wanted.fifo {
            out.push(("fifo", now.fifo.to_string(), wanted.fifo.to_string()));
        }
        if now.volatile != wanted.volatile {
            out.push((
                "volatile",
                now.volatile.to_string(),
                wanted.volatile.to_string(),
            ));
        }
    }
    out
}

/// The partitions of a stream (doc 53).
const PARTITIONS: (u64, u64) = (1, 1000);

/// The partitions of a stream only go up: the records of a key stay in the partition they went to.
fn check_partitions(now: u32, wanted: u32) -> Result<(), TabaError> {
    if wanted < now {
        return Err(field_error(
            ErrorCode::ValidationFailed,
            "partitions",
            &format!("The stream has {now} partitions; the number only goes up."),
        ));
    }
    Ok(())
}

/// A number within the range; negative is also outside the range.
fn in_range(field: &str, value: i64, range: (u64, u64)) -> Result<u64, TabaError> {
    match u64::try_from(value) {
        Ok(v) => validation::in_range(field, v, range).map(|()| v),
        Err(_) => Err(out_of_range(
            field,
            &format!("{field} must be between {} and {}.", range.0, range.1),
        )),
    }
}

impl Topics {
    pub fn new(
        rules: TopicRules,
        store: Arc<dyn TopicStore>,
        clock: Arc<dyn Clock>,
        definitions: Vec<TopicDefinition>,
    ) -> Self {
        let map = definitions
            .into_iter()
            .map(|d| (d.name.clone(), Arc::new(d)))
            .collect();
        Self {
            rules,
            store,
            clock,
            map: RwLock::new(map),
            writer: tokio::sync::Mutex::new(()),
            removed_hooks: Mutex::new(Vec::new()),
            event_hooks: Mutex::new(Vec::new()),
            replicator: OnceLock::new(),
        }
    }

    /// The definitions the node database holds, whether or not they are in memory (a cluster node does not load them
    /// on start: it takes them over only if it starts alone, doc 07, section 10.5).
    pub async fn stored(&self) -> io::Result<Vec<TopicDefinition>> {
        let store = self.store.clone();
        tokio::task::spawn_blocking(move || store.load_all())
            .await
            .map_err(io::Error::other)?
    }

    /// Deletes every definition from the node database (the node joins a cluster and receives its definitions).
    pub async fn forget_stored(&self) {
        let store = self.store.clone();
        let result = tokio::task::spawn_blocking(move || {
            for definition in store.load_all()? {
                store.delete(&definition.name)?;
            }
            Ok::<(), io::Error>(())
        })
        .await;
        if !matches!(result, Ok(Ok(()))) {
            tracing::warn!("could not clear the stored topic definitions");
        }
    }

    /// Registers who needs to know when a topic disappears (the messages go with it).
    pub fn on_removed(&self, hook: RemovedHook) {
        self.removed_hooks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(hook);
    }

    /// Registers who follows each change to the table (creation, change, removal).
    pub fn on_event(&self, hook: TopicHook) {
        self.event_hooks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(hook);
    }

    fn emit(&self, event: &TopicEvent) {
        let hooks = self
            .event_hooks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        for hook in hooks {
            hook(event);
        }
    }

    /// Attaches the propagation to the other nodes (`mode=production`). Only the first call counts.
    pub fn set_replicator(&self, replicator: Arc<dyn TopicReplicator>) {
        let _ = self.replicator.set(replicator);
    }

    /// A change's `register`, on the node that receives it: it can only be applied if the current state
    /// allows it (a name that already exists, a topic that does not exist, a different expected `id`).
    pub fn check_change(&self, change: &TopicChange) -> Result<(), TabaError> {
        let map = self.read();
        match change {
            TopicChange::Create(def) if map.contains_key(&def.name) => Err(TabaError::new(
                ErrorCode::TopicAlreadyExists,
                "A topic with this name already exists.",
            )),
            TopicChange::Update(def) if !map.contains_key(&def.name) => Err(Self::not_found()),
            TopicChange::Delete {
                name, expected_id, ..
            } => match map.get(name) {
                None => Err(Self::not_found()),
                Some(current) if expected_id.as_ref().is_some_and(|id| *id != current.id) => {
                    Err(TabaError::new(
                        ErrorCode::ClusterConflict,
                        "The current topic has another id: it was deleted and recreated.",
                    ))
                }
                Some(_) => Ok(()),
            },
            _ => Ok(()),
        }
    }

    /// The commit of a creation or change: writes and takes effect, without the write lock (whoever
    /// coordinates already holds it). Repeating is harmless.
    pub async fn apply_save(&self, definition: TopicDefinition) -> Result<(), TabaError> {
        let to_save = definition.clone();
        self.persist(move |store| store.save(&to_save)).await?;
        self.write()
            .insert(definition.name.clone(), Arc::new(definition.clone()));
        self.emit(&TopicEvent::Saved(definition));
        Ok(())
    }

    /// The commit of a removal: deletes the definition and tells whoever keeps the topic's messages.
    /// Deleting what does not exist is no error.
    pub async fn apply_delete(&self, name: &str) -> Result<(), TabaError> {
        let Some(current) = self.read().get(name).cloned() else {
            return Ok(());
        };
        let to_delete = name.to_owned();
        self.persist(move |store| store.delete(&to_delete)).await?;
        self.write().remove(name);
        self.emit(&TopicEvent::Deleted {
            name: name.to_owned(),
            id: current.id.clone(),
        });
        let mut gone = vec![name.to_owned()];
        if current.queue().is_some() {
            gone.push(format!("{name}{}", self.rules.dead_letter_suffix));
        }
        let hooks = self
            .removed_hooks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        for hook in hooks {
            hook(&gone);
        }
        Ok(())
    }

    /// The definitions with `id` from `from` (inclusive), in `id` order, at most
    /// `limit` plus one (the extra one says whether there are more): it is the `GET /cluster/topics` stream.
    pub fn definitions_from(
        &self,
        from: Option<&str>,
        limit: usize,
    ) -> (Vec<TopicDefinition>, bool) {
        let mut all: Vec<TopicDefinition> = self
            .read()
            .values()
            .filter(|d| from.is_none_or(|f| d.id.as_str() >= f))
            .map(|d| TopicDefinition::clone(d))
            .collect();
        all.sort_by(|a, b| a.id.cmp(&b.id));
        let more = all.len() > limit;
        all.truncate(limit);
        (all, more)
    }

    /// What the new node receives from the topic stream: stores the definition it does not have yet.
    pub async fn load_remote(&self, definition: TopicDefinition) -> Result<(), TabaError> {
        let same = self
            .read()
            .get(&definition.name)
            .is_some_and(|d| d.id == definition.id);
        if same {
            return Ok(());
        }
        self.apply_save(definition).await
    }

    /// A topic's stored definition (the one the cluster replicates), without the dead-letter.
    pub fn definition(&self, name: &str) -> Option<TopicDefinition> {
        self.read().get(name).map(|d| TopicDefinition::clone(d))
    }

    /// The topic names (queues and distributors).
    pub fn names(&self) -> Vec<String> {
        self.read().keys().cloned().collect()
    }

    /// The volatile queues, for the idleness clock.
    pub fn volatile_queues(&self) -> Vec<VolatileQueue> {
        self.read()
            .values()
            .filter_map(|d| {
                let queue = d.queue()?;
                queue.volatile.then(|| VolatileQueue {
                    name: d.name.clone(),
                    id: d.id.clone(),
                    created_ms: d.created_ms,
                    idle_timeout_secs: queue
                        .idle_timeout
                        .unwrap_or(self.rules.idle_timeout_default),
                })
            })
            .collect()
    }

    /// `true` if a topic with this `id` exists.
    pub fn has_id(&self, id: &str) -> bool {
        self.read().values().any(|d| d.id == id)
    }

    pub fn rules(&self) -> &TopicRules {
        &self.rules
    }

    /// How many topics (queues and distributors) exist; dead-letters do not count.
    pub fn count(&self) -> usize {
        self.read().len()
    }

    fn read(&self) -> RwLockReadGuard<'_, BTreeMap<String, Arc<TopicDefinition>>> {
        self.map.read().unwrap_or_else(|e| e.into_inner())
    }

    fn write(&self) -> RwLockWriteGuard<'_, BTreeMap<String, Arc<TopicDefinition>>> {
        self.map.write().unwrap_or_else(|e| e.into_inner())
    }

    fn view(&self, definition: &Arc<TopicDefinition>) -> TopicView {
        let effective = match &definition.spec {
            Spec::Queue(q) => Some([
                q.max_message_bytes
                    .unwrap_or(self.rules.max_message_bytes_default),
                q.ttl.unwrap_or(self.rules.ttl_default),
                q.max_deliveries
                    .unwrap_or(self.rules.max_deliveries_default),
            ]),
            // A stream has no delivery limit: the third value is never read.
            Spec::Stream(s) => Some([
                s.max_message_bytes
                    .unwrap_or(self.rules.max_message_bytes_default),
                s.ttl.unwrap_or(self.rules.ttl_default),
                0,
            ]),
            Spec::Distributor { .. } => None,
        };
        TopicView {
            definition: Arc::clone(definition),
            dead_letter_of: None,
            effective,
        }
    }

    /// A queue's dead-letter: the values are the source's, read-only, and it
    /// is not FIFO (doc 13, section 12.10).
    fn dead_letter_view(&self, source: &Arc<TopicDefinition>) -> TopicView {
        let mut view = self.view(source);
        let definition = Arc::make_mut(&mut view.definition);
        definition.name = format!("{}{}", source.name, self.rules.dead_letter_suffix);
        definition.id = dead_letter_id(&source.id);
        if let Spec::Queue(q) = &mut definition.spec {
            q.fifo = false;
        }
        view.dead_letter_of = Some(source.name.clone());
        view
    }

    /// The source queue, if `name` is the name of the dead-letter of a queue that exists.
    fn dead_letter_source(&self, name: &str) -> Option<Arc<TopicDefinition>> {
        let source = name.strip_suffix(self.rules.dead_letter_suffix.as_str())?;
        self.read()
            .get(source)
            .filter(|d| d.queue().is_some())
            .cloned()
    }

    fn not_found() -> TabaError {
        TabaError::new(ErrorCode::TopicNotFound, "The topic does not exist.")
    }

    /// `404` if it does not exist, `409` if it is the dead-letter (read-only).
    fn writable(&self, name: &str) -> Result<TopicDefinition, TabaError> {
        if let Some(definition) = self.read().get(name) {
            return Ok(TopicDefinition::clone(definition));
        }
        if self.dead_letter_source(name).is_some() {
            return Err(TabaError::new(
                ErrorCode::TopicReadOnly,
                "The dead-letter is read-only: change the source queue.",
            ));
        }
        Err(Self::not_found())
    }

    async fn persist<F>(&self, op: F) -> Result<(), TabaError>
    where
        F: FnOnce(&dyn TopicStore) -> io::Result<()> + Send + 'static,
    {
        let store = self.store.clone();
        match tokio::task::spawn_blocking(move || op(store.as_ref())).await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(e)) => {
                tracing::error!(error = %e, "failed to write the topic definition");
                Err(TabaError::internal())
            }
            Err(e) => {
                tracing::error!(error = %e, "writing the topic definition failed");
                Err(TabaError::internal())
            }
        }
    }

    pub fn get(&self, name: &str) -> Result<TopicView, TabaError> {
        if let Some(definition) = self.read().get(name) {
            return Ok(self.view(definition));
        }
        self.dead_letter_source(name)
            .map(|source| self.dead_letter_view(&source))
            .ok_or_else(Self::not_found)
    }

    /// The queues a distributor with these prefixes reaches: those that have one of them at the
    /// start of the name, in name order. The dead-letter has no stored definition, so it
    /// never comes in here, as doc 13, section 12.10 dictates.
    pub fn queues_with_prefix(&self, prefixes: &[String]) -> Vec<TopicView> {
        self.read()
            .values()
            .filter(|d| d.queue().is_some() && prefixes.iter().any(|p| d.name.starts_with(p)))
            .map(|d| self.view(d))
            .collect()
    }

    /// The queues a publication on this distributor reaches (doc 16): the ones of its prefixes and the exact targets
    /// whose rule matches the publication, following the targets that are distributors up to [`routing::MAX_DEPTH`]
    /// and never twice through the same one. A queue reached twice gets one copy; a target whose queue no longer exists
    /// is skipped. In name order.
    pub fn distribution_queues(
        &self,
        definition: &TopicDefinition,
        routing: &Routing,
    ) -> Vec<TopicView> {
        let map = self.read();
        let mut queues: BTreeMap<String, Arc<TopicDefinition>> = BTreeMap::new();
        let mut seen = std::collections::BTreeSet::new();
        let mut pending = vec![(Arc::new(definition.clone()), 0usize)];
        while let Some((distributor, depth)) = pending.pop() {
            if !seen.insert(distributor.name.clone()) {
                continue;
            }
            if let Some(prefixes) = distributor.prefixes()
                && !prefixes.is_empty()
            {
                for d in map.values() {
                    if d.queue().is_some() && prefixes.iter().any(|p| d.name.starts_with(p)) {
                        queues.insert(d.name.clone(), d.clone());
                    }
                }
            }
            for target in distributor.targets().unwrap_or_default() {
                if !target.matches(routing) {
                    continue;
                }
                match &target.destination {
                    Destination::Queue(name) => {
                        if let Some(d) = map.get(name).filter(|d| d.queue().is_some()) {
                            queues.insert(name.clone(), d.clone());
                        }
                    }
                    Destination::Distributor(name) if depth + 1 < routing::MAX_DEPTH => {
                        if let Some(d) = map.get(name).filter(|d| d.prefixes().is_some()) {
                            pending.push((d.clone(), depth + 1));
                        }
                    }
                    Destination::Distributor(_) => {}
                }
            }
        }
        drop(map);
        queues.values().map(|d| self.view(d)).collect()
    }

    /// The streams a publication on this distributor reaches (doc 53, STR-07): the ones of its prefixes and the exact
    /// targets that name a stream, by the same walk as [`Self::distribution_queues`] (which keeps returning queues only).
    pub fn distribution_streams(
        &self,
        definition: &TopicDefinition,
        routing: &Routing,
    ) -> Vec<TopicView> {
        let map = self.read();
        if !map.values().any(|d| d.stream().is_some()) {
            return Vec::new();
        }
        let mut streams: BTreeMap<String, Arc<TopicDefinition>> = BTreeMap::new();
        let mut seen = std::collections::BTreeSet::new();
        let mut pending = vec![(Arc::new(definition.clone()), 0usize)];
        while let Some((distributor, depth)) = pending.pop() {
            if !seen.insert(distributor.name.clone()) {
                continue;
            }
            if let Some(prefixes) = distributor.prefixes()
                && !prefixes.is_empty()
            {
                for d in map.values() {
                    if d.stream().is_some() && prefixes.iter().any(|p| d.name.starts_with(p)) {
                        streams.insert(d.name.clone(), d.clone());
                    }
                }
            }
            for target in distributor.targets().unwrap_or_default() {
                if !target.matches(routing) {
                    continue;
                }
                match &target.destination {
                    Destination::Queue(name) => {
                        if let Some(d) = map.get(name).filter(|d| d.stream().is_some()) {
                            streams.insert(name.clone(), d.clone());
                        }
                    }
                    Destination::Distributor(name) if depth + 1 < routing::MAX_DEPTH => {
                        if let Some(d) = map.get(name).filter(|d| d.prefixes().is_some()) {
                            pending.push((d.clone(), depth + 1));
                        }
                    }
                    Destination::Distributor(_) => {}
                }
            }
        }
        drop(map);
        streams.values().map(|d| self.view(d)).collect()
    }

    /// The stream topics of the table.
    pub fn streams(&self) -> Vec<Arc<TopicDefinition>> {
        self.read()
            .values()
            .filter(|d| d.stream().is_some())
            .cloned()
            .collect()
    }

    /// The distributor with the targets added and removed: a target already there is not added twice and one that is
    /// not there is not an error (the same binding twice is one binding). The destinations must exist, and a
    /// distributor target may not lead back to this one.
    pub fn apply_targets(
        &self,
        mut current: TopicDefinition,
        add: &[Target],
        remove: &[Target],
    ) -> Result<TopicDefinition, TabaError> {
        let map = self.read();
        let name = current.name.clone();
        let Spec::Distributor { targets, .. } = &mut current.spec else {
            return Err(not_applicable("targets", "a queue"));
        };
        for target in remove {
            targets.retain(|t| t != target);
        }
        for target in add {
            if targets.contains(target) {
                continue;
            }
            match &target.destination {
                Destination::Queue(queue) => {
                    if !map.get(queue).is_some_and(|d| d.is_destination()) {
                        return Err(TabaError::new(
                            ErrorCode::TopicNotFound,
                            format!("The target queue `{queue}` does not exist."),
                        ));
                    }
                }
                Destination::Distributor(next) => {
                    if !map.get(next).is_some_and(|d| d.prefixes().is_some()) {
                        return Err(TabaError::new(
                            ErrorCode::TopicNotFound,
                            format!("The target distributor `{next}` does not exist."),
                        ));
                    }
                    if leads_to(&map, next, &name) {
                        return Err(field_error(
                            ErrorCode::ValidationFailed,
                            "distributor",
                            "The target would make a cycle of distributors.",
                        ));
                    }
                }
            }
            targets.push(target.clone());
        }
        if targets.len() > routing::MAX_TARGETS {
            return Err(field_error(
                ErrorCode::ValidationOutOfRange,
                "targets",
                &format!(
                    "A distributor has at most {} targets.",
                    routing::MAX_TARGETS
                ),
            ));
        }
        drop(map);
        Ok(current)
    }

    /// `POST` and `DELETE /topics/{topic}/targets`: adds and removes exact targets of a distributor. In the cluster the
    /// owner of the definition applies them to the targets it has ([`TopicReplicator::targets`]).
    pub async fn change_targets(
        &self,
        name: &str,
        add: Vec<Target>,
        remove: Vec<Target>,
    ) -> Result<TopicView, TabaError> {
        match self.replicator.get() {
            Some(replicator) => {
                self.writable(name)?;
                replicator.targets(name.to_owned(), add, remove).await?;
            }
            None => {
                let _writer = self.writer.lock().await;
                let current = self.writable(name)?;
                let updated = self.apply_targets(current, &add, &remove)?;
                self.apply_save(updated).await?;
            }
        }
        self.get(name)
    }

    pub async fn create(&self, request: CreateTopic) -> Result<TopicView, TabaError> {
        self.create_checked(request, false).await
    }

    /// Like `create`; with `enforce_volatile_limit` (the `autoCreate`), it refuses the volatile queue that
    /// would exceed `topics.volatile.max-count` (`422`). The count is local and done under the
    /// write lock (doc 15, section 14.4).
    pub async fn create_checked(
        &self,
        request: CreateTopic,
        enforce_volatile_limit: bool,
    ) -> Result<TopicView, TabaError> {
        let (spec, tags) = self.validate_create(&request)?;
        let _writer = self.writer.lock().await;
        if enforce_volatile_limit
            && matches!(&spec, Spec::Queue(queue) if queue.volatile)
            && let Some(max) = self.rules.volatile_max_count
            && self.volatile_queues().len() >= max as usize
        {
            return Err(TabaError::new(
                ErrorCode::TopicVolatileLimit,
                "The volatile queue ceiling (topics.volatile.max-count) was reached.",
            ));
        }
        if self.read().contains_key(&request.name) {
            return Err(TabaError::new(
                ErrorCode::TopicAlreadyExists,
                "A topic with this name already exists.",
            ));
        }
        let now = self.clock.now_millis();
        let definition = TopicDefinition {
            id: id::new_at(now),
            name: request.name,
            created_ms: now,
            tags,
            spec,
        };
        match self.replicator.get() {
            Some(replicator) => {
                replicator
                    .replicate(TopicChange::Create(definition.clone()))
                    .await?;
            }
            None => self.apply_save(definition.clone()).await?,
        }
        Ok(self.view(&Arc::new(definition)))
    }

    pub async fn update(&self, name: &str, request: UpdateTopic) -> Result<TopicView, TabaError> {
        let _writer = self.writer.lock().await;
        let current = self.writable(name)?;
        let updated = self.apply_update(current, request)?;
        match self.replicator.get() {
            Some(replicator) => {
                replicator
                    .replicate(TopicChange::Update(updated.clone()))
                    .await?;
            }
            None => self.apply_save(updated.clone()).await?,
        }
        Ok(self.view(&Arc::new(updated)))
    }

    /// `PUT /topics/{topic}`: takes the topic to the declared state (D215: what is absent goes back to the default).
    /// Creates it if it does not exist; changes the mutable fields if it does; with another type, `fifo` or
    /// `volatile`, refuses or recreates it as `recreate` says (D216). In the cluster the owner of the definition
    /// decides, so two `PUT`s at the same time do not step on each other.
    pub async fn put(
        &self,
        request: CreateTopic,
        recreate: Recreate,
        expected_id: Option<String>,
    ) -> Result<(TopicView, PutOutcome), TabaError> {
        let (spec, tags) = self.validate_create(&request)?;
        let _writer = self.writer.lock().await;
        let now = self.clock.now_millis();
        let desired = TopicDefinition {
            id: id::new_at(now),
            name: request.name,
            created_ms: now,
            tags,
            spec,
        };
        let name = desired.name.clone();
        let outcome = match self.replicator.get() {
            Some(replicator) => replicator.put(desired, recreate, expected_id).await?,
            None => match self.plan_put(desired, recreate, expected_id.as_deref())? {
                PutPlan::Create(d) => {
                    self.apply_save(d).await?;
                    PutOutcome::Created
                }
                PutPlan::Update(d) => {
                    self.apply_save(d).await?;
                    PutOutcome::Updated
                }
                PutPlan::Recreate(d) => {
                    self.apply_delete(&d.name).await?;
                    self.apply_save(d).await?;
                    PutOutcome::Recreated
                }
                PutPlan::Unchanged(_) => PutOutcome::Unchanged,
            },
        };
        let definition = self.read().get(&name).cloned().ok_or_else(|| {
            TabaError::new(
                ErrorCode::ClusterConflict,
                "The topic was removed while the request was in flight; repeat it.",
            )
        })?;
        Ok((self.view(&definition), outcome))
    }

    /// Decides a `PUT` against this node's table (on the definition's owner, under the definition's lock).
    /// `expected_id`: with `Recreate::Always`, the `id` whoever received the call found empty; another `id`
    /// means the topic changed in the meantime.
    pub fn plan_put(
        &self,
        desired: TopicDefinition,
        recreate: Recreate,
        expected_id: Option<&str>,
    ) -> Result<PutPlan, TabaError> {
        let Some(current) = self.definition(&desired.name) else {
            return Ok(PutPlan::Create(desired));
        };
        if let (Some(now), Some(wanted)) = (current.stream(), desired.stream()) {
            check_partitions(now.partitions, wanted.partitions)?;
        }
        let differences = immutable_differences(&current, &desired);
        if differences.is_empty() {
            let mut merged = TopicDefinition {
                id: current.id.clone(),
                created_ms: current.created_ms,
                ..desired
            };
            // The exact targets are bindings, changed one at a time (`/topics/{topic}/targets`): the declared state of
            // the distributor does not carry them, so it keeps the ones it has.
            if let (Spec::Distributor { targets, .. }, Some(current_targets)) =
                (&mut merged.spec, current.targets())
            {
                *targets = current_targets.to_vec();
            }
            return Ok(if merged == current {
                PutPlan::Unchanged(current)
            } else {
                PutPlan::Update(merged)
            });
        }
        let changed_meanwhile = || {
            TabaError::new(
                ErrorCode::ClusterConflict,
                "The topic changed while the request was in flight; repeat it.",
            )
            .with_retry_after(1)
        };
        match recreate {
            Recreate::Never => {
                let mut error = TabaError::new(
                    ErrorCode::TopicImmutableMismatch,
                    "The topic exists with another type, fifo, volatile or cleanupPolicy, which cannot change in \
                     place. Use recreate=if-empty or recreate=always to remove it and create it again.",
                );
                for (field, now, wanted) in differences {
                    error = error.with_detail(
                        field,
                        ErrorCode::TopicImmutableMismatch,
                        format!("It is {now}; the request asks for {wanted}."),
                    );
                }
                Err(error)
            }
            Recreate::IfEmpty => Err(changed_meanwhile()),
            Recreate::Always if expected_id.is_some_and(|id| id != current.id) => {
                Err(changed_meanwhile())
            }
            Recreate::Always => Ok(PutPlan::Recreate(desired)),
        }
    }

    /// The `id` of the current topic when the `PUT` would need to recreate it (another type, `fifo` or `volatile`
    /// in this node's table); `None` when it does not exist or only mutable fields change. Validates the request.
    pub fn needs_recreate(&self, request: &CreateTopic) -> Result<Option<String>, TabaError> {
        let (spec, tags) = self.validate_create(request)?;
        let Some(current) = self.definition(&request.name) else {
            return Ok(None);
        };
        let desired = TopicDefinition {
            id: current.id.clone(),
            name: current.name.clone(),
            created_ms: current.created_ms,
            tags,
            spec,
        };
        Ok((!immutable_differences(&current, &desired).is_empty()).then_some(current.id))
    }

    /// Removes the topic. The messages go with it, when there are any. Always works,
    /// without checking pending messages (doc 02, section 3.3).
    pub async fn delete(&self, name: &str) -> Result<(), TabaError> {
        self.delete_checked(name, None).await
    }

    /// Like `delete`, but only deletes if the topic still has the expected `id`: a queue deleted and
    /// **recreated** along the way is not deleted by mistake (doc 15, section 14.5).
    pub async fn delete_expected(&self, name: &str, expected_id: &str) -> Result<(), TabaError> {
        self.delete_checked(name, Some(expected_id)).await
    }

    async fn delete_checked(&self, name: &str, expected_id: Option<&str>) -> Result<(), TabaError> {
        let _writer = self.writer.lock().await;
        let current = self.writable(name)?;
        if expected_id.is_some_and(|id| id != current.id) {
            return Err(Self::not_found());
        }
        let name = current.name;
        match self.replicator.get() {
            Some(replicator) => {
                replicator
                    .replicate(TopicChange::Delete {
                        name,
                        id: current.id,
                        expected_id: expected_id.map(str::to_owned),
                    })
                    .await
            }
            None => self.apply_delete(&name).await,
        }
    }

    fn validate_create(
        &self,
        request: &CreateTopic,
    ) -> Result<(Spec, BTreeMap<String, String>), TabaError> {
        validation::topic_name(&request.name, &self.rules.dead_letter_suffix)
            .map_err(|e| with_field(e, "name"))?;
        let tags = request.tags.clone().unwrap_or_default();
        validation::tags(&tags)?;

        let spec = match request.kind {
            Kind::Distributor => {
                for (field, present) in [
                    ("volatile", request.volatile.is_some()),
                    ("idleTimeout", request.idle_timeout.is_some()),
                    ("fifo", request.fifo.is_some()),
                    ("maxMessageBytes", request.max_message_bytes.is_some()),
                    ("ttl", request.ttl.is_some()),
                    ("maxDeliveries", request.max_deliveries.is_some()),
                    ("partitions", request.stream.partitions.is_some()),
                    ("maxBytes", request.stream.max_bytes.is_some()),
                    ("cleanupPolicy", request.stream.cleanup_policy.is_some()),
                    ("localTtl", request.stream.local_ttl.is_some()),
                    ("localMaxBytes", request.stream.local_max_bytes.is_some()),
                ] {
                    if present {
                        return Err(not_applicable(field, "a distributor topic"));
                    }
                }
                let prefixes = request.prefixes.clone().unwrap_or_default();
                validation::prefixes(&prefixes)?;
                Spec::Distributor {
                    prefixes,
                    targets: Vec::new(),
                }
            }
            Kind::Stream => {
                for (field, present) in [
                    ("prefixes", request.prefixes.is_some()),
                    ("volatile", request.volatile.is_some()),
                    ("idleTimeout", request.idle_timeout.is_some()),
                    ("fifo", request.fifo.is_some()),
                    ("maxDeliveries", request.max_deliveries.is_some()),
                ] {
                    if present {
                        return Err(not_applicable(field, "a stream"));
                    }
                }
                let partitions = request
                    .stream
                    .partitions
                    .unwrap_or(i64::from(self.rules.partitions_default));
                let cleanup = match &request.stream.cleanup_policy {
                    None => CleanupPolicy::Delete,
                    Some(value) => CleanupPolicy::parse(value).ok_or_else(|| {
                        field_error(
                            ErrorCode::ValidationFailed,
                            "cleanupPolicy",
                            "Use `delete`, `compact` or `compact,delete`.",
                        )
                    })?,
                };
                let stream = StreamSpec {
                    partitions: in_range("partitions", partitions, PARTITIONS)? as u32,
                    max_message_bytes: request
                        .max_message_bytes
                        .map(|v| self.max_message_bytes(v))
                        .transpose()?,
                    ttl: request
                        .ttl
                        .map(|v| in_range("ttl", v, validation::TTL_SECS))
                        .transpose()?,
                    max_bytes: request
                        .stream
                        .max_bytes
                        .map(|v| in_range("maxBytes", v, (1, u64::MAX)))
                        .transpose()?,
                    cleanup,
                    local_ttl: request
                        .stream
                        .local_ttl
                        .map(|v| in_range("localTtl", v, (1, u64::MAX)))
                        .transpose()?,
                    local_max_bytes: request
                        .stream
                        .local_max_bytes
                        .map(|v| in_range("localMaxBytes", v, (1, u64::MAX)))
                        .transpose()?,
                };
                self.check_retention(&stream)?;
                Spec::Stream(stream)
            }
            Kind::Queue => {
                for (field, present) in [
                    ("partitions", request.stream.partitions.is_some()),
                    ("maxBytes", request.stream.max_bytes.is_some()),
                    ("cleanupPolicy", request.stream.cleanup_policy.is_some()),
                    ("localTtl", request.stream.local_ttl.is_some()),
                    ("localMaxBytes", request.stream.local_max_bytes.is_some()),
                ] {
                    if present {
                        return Err(not_applicable(field, "a queue"));
                    }
                }
                if request.prefixes.is_some() {
                    return Err(not_applicable("prefixes", "a queue"));
                }
                let volatile = request.volatile.unwrap_or(false);
                if request.idle_timeout.is_some() && !volatile {
                    return Err(not_applicable(
                        "idleTimeout",
                        "a queue that is not volatile",
                    ));
                }
                let idle_timeout = if volatile {
                    let wanted = request
                        .idle_timeout
                        .unwrap_or(self.rules.idle_timeout_default as i64);
                    Some(in_range(
                        "idleTimeout",
                        wanted,
                        validation::IDLE_TIMEOUT_SECS,
                    )?)
                } else {
                    None
                };
                let fifo = request.fifo.unwrap_or(false);
                Spec::Queue(QueueSpec {
                    volatile,
                    idle_timeout,
                    fifo,
                    max_message_bytes: request
                        .max_message_bytes
                        .map(|v| self.max_message_bytes(v))
                        .transpose()?,
                    ttl: request
                        .ttl
                        .map(|v| in_range("ttl", v, validation::TTL_SECS))
                        .transpose()?,
                    max_deliveries: request
                        .max_deliveries
                        .map(|v| in_range("maxDeliveries", v, validation::MAX_DELIVERIES))
                        .transpose()?,
                })
            }
        };
        Ok((spec, tags))
    }

    /// What a stream's retention fields may be together: a compacted stream has no retention by age or size, and the
    /// tiered fields need the backup and stay below the retention they shorten on disk (D300, D327).
    fn check_retention(&self, stream: &StreamSpec) -> Result<(), TabaError> {
        if !stream.cleanup.deletes() {
            for (field, present) in [
                ("ttl", stream.ttl.is_some()),
                ("maxBytes", stream.max_bytes.is_some()),
            ] {
                if present {
                    return Err(not_applicable(field, "a stream with cleanupPolicy compact"));
                }
            }
        }
        let tiered = stream.local_ttl.is_some() || stream.local_max_bytes.is_some();
        if !tiered {
            return Ok(());
        }
        if stream.cleanup.compacts() {
            let field = if stream.local_ttl.is_some() {
                "localTtl"
            } else {
                "localMaxBytes"
            };
            return Err(not_applicable(field, "a compacted stream"));
        }
        if !self.rules.backup {
            return Err(TabaError::new(
                ErrorCode::BackupNotConfigured,
                "A tiered stream (localTtl, localMaxBytes) needs the S3 backup (backup.s3.bucket).",
            ));
        }
        if let Some(local) = stream.local_ttl {
            let ttl = stream.ttl.unwrap_or(self.rules.ttl_default);
            if local >= ttl {
                return Err(field_error(
                    ErrorCode::ValidationOutOfRange,
                    "localTtl",
                    &format!("localTtl must be below the ttl of the stream ({ttl})."),
                ));
            }
        }
        if let (Some(local), Some(max)) = (stream.local_max_bytes, stream.max_bytes)
            && local >= max
        {
            return Err(field_error(
                ErrorCode::ValidationOutOfRange,
                "localMaxBytes",
                &format!("localMaxBytes must be below the maxBytes of the stream ({max})."),
            ));
        }
        Ok(())
    }

    /// `maxMessageBytes`: from 1 up to `message.hard-limit` (if there is one).
    fn max_message_bytes(&self, value: i64) -> Result<u64, TabaError> {
        let max = self.rules.hard_limit.unwrap_or(u64::MAX);
        let v = in_range("maxMessageBytes", value, (1, u64::MAX))?;
        if v > max {
            return Err(field_error(
                ErrorCode::ValidationMaxBytesAboveHardLimit,
                "maxMessageBytes",
                &format!("maxMessageBytes cannot exceed {max} (message.hard-limit)."),
            ));
        }
        Ok(v)
    }

    fn apply_update(
        &self,
        mut topic: TopicDefinition,
        request: UpdateTopic,
    ) -> Result<TopicDefinition, TabaError> {
        if let Some(field) = request.immutable_present.first() {
            return Err(field_error(
                ErrorCode::ValidationImmutableField,
                field,
                &format!("`{field}` cannot be changed."),
            ));
        }
        if let Some(tags) = request.tags {
            validation::tags(&tags)?;
            topic.tags = tags;
        }
        if !matches!(topic.spec, Spec::Stream(_)) {
            for (field, present) in [
                ("partitions", request.partitions.is_some()),
                ("maxBytes", request.max_bytes != Patch::Absent),
                ("localTtl", request.local_ttl != Patch::Absent),
                ("localMaxBytes", request.local_max_bytes != Patch::Absent),
            ] {
                if present {
                    return Err(not_applicable(field, "a topic that is not a stream"));
                }
            }
        }
        match &mut topic.spec {
            Spec::Stream(stream) => {
                for (field, present) in [
                    ("prefixes", request.prefixes.is_some()),
                    ("idleTimeout", request.idle_timeout.is_some()),
                    ("maxDeliveries", request.max_deliveries != Patch::Absent),
                ] {
                    if present {
                        return Err(not_applicable(field, "a stream"));
                    }
                }
                if let Some(wanted) = request.partitions {
                    let wanted = in_range("partitions", wanted, PARTITIONS)? as u32;
                    check_partitions(stream.partitions, wanted)?;
                    stream.partitions = wanted;
                }
                match request.max_message_bytes {
                    Patch::Absent => {}
                    Patch::Null => stream.max_message_bytes = None,
                    Patch::Value(v) => stream.max_message_bytes = Some(self.max_message_bytes(v)?),
                }
                match request.ttl {
                    Patch::Absent => {}
                    Patch::Null => stream.ttl = None,
                    Patch::Value(v) => stream.ttl = Some(in_range("ttl", v, validation::TTL_SECS)?),
                }
                match request.max_bytes {
                    Patch::Absent => {}
                    Patch::Null => stream.max_bytes = None,
                    Patch::Value(v) => {
                        stream.max_bytes = Some(in_range("maxBytes", v, (1, u64::MAX))?)
                    }
                }
                match request.local_ttl {
                    Patch::Absent => {}
                    Patch::Null => stream.local_ttl = None,
                    Patch::Value(v) => {
                        stream.local_ttl = Some(in_range("localTtl", v, (1, u64::MAX))?)
                    }
                }
                match request.local_max_bytes {
                    Patch::Absent => {}
                    Patch::Null => stream.local_max_bytes = None,
                    Patch::Value(v) => {
                        stream.local_max_bytes = Some(in_range("localMaxBytes", v, (1, u64::MAX))?)
                    }
                }
                self.check_retention(stream)?;
            }
            Spec::Distributor { prefixes, .. } => {
                for (field, present) in [
                    ("idleTimeout", request.idle_timeout.is_some()),
                    (
                        "maxMessageBytes",
                        request.max_message_bytes != Patch::Absent,
                    ),
                    ("ttl", request.ttl != Patch::Absent),
                    ("maxDeliveries", request.max_deliveries != Patch::Absent),
                ] {
                    if present {
                        return Err(not_applicable(field, "a distributor topic"));
                    }
                }
                if let Some(new) = request.prefixes {
                    validation::prefixes(&new)?;
                    *prefixes = new;
                }
            }
            Spec::Queue(queue) => {
                if request.prefixes.is_some() {
                    return Err(not_applicable("prefixes", "a queue"));
                }
                if let Some(wanted) = request.idle_timeout {
                    if !queue.volatile {
                        return Err(not_applicable(
                            "idleTimeout",
                            "a queue that is not volatile",
                        ));
                    }
                    queue.idle_timeout = Some(in_range(
                        "idleTimeout",
                        wanted,
                        validation::IDLE_TIMEOUT_SECS,
                    )?);
                }
                match request.max_message_bytes {
                    Patch::Absent => {}
                    Patch::Null => queue.max_message_bytes = None,
                    Patch::Value(v) => queue.max_message_bytes = Some(self.max_message_bytes(v)?),
                }
                match request.ttl {
                    Patch::Absent => {}
                    Patch::Null => queue.ttl = None,
                    Patch::Value(v) => {
                        queue.ttl = Some(in_range("ttl", v, validation::TTL_SECS)?);
                    }
                }
                match request.max_deliveries {
                    Patch::Absent => {}
                    Patch::Null => queue.max_deliveries = None,
                    Patch::Value(v) => {
                        queue.max_deliveries =
                            Some(in_range("maxDeliveries", v, validation::MAX_DELIVERIES)?);
                    }
                }
            }
        }
        Ok(topic)
    }
}

#[cfg(test)]
mod tests;

//! Transactions under chaos (doc 37 and 55; level **C**): a three-node cluster is hit by a seeded sequence of faults while
//! clients move messages from a queue to another queue and to a stream, each in one transaction that acknowledges the
//! input and publishes the output. At the end every input that was confirmed has **exactly one** output in each place:
//! an output missing is a transaction that lost a part, an output twice is one that was applied twice or a message
//! delivered while a transaction held it.
//!
//! The faults are applied as in `tests/chaos.rs`: one at a time, drawn from the seed.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use taba_node::core::clock::Clock;

use common::cluster::{TestCluster, eventually, settled};
use common::history::Rng;

const INPUT: &str = "txn-in";
const OUTPUT: &str = "txn-out";
const LOG: &str = "txn-log";
const FAULTS: usize = 10;
const CALL_TIMEOUT: Duration = Duration::from_secs(3);
/// As in `tests/chaos.rs`.
const CONFIG: &[(&str, &str)] = &[
    ("TABA_CLUSTER_CHANNEL_RECONNECT_RETRIES", "100000"),
    ("TABA_CLUSTER_CHANNEL_QUEUE_MAX_AGE", "600s"),
    ("TABA_WRITE_PENDING_TTL", "10s"),
];

#[derive(Default)]
struct Seen {
    /// The inputs whose publication was confirmed.
    confirmed: BTreeSet<u64>,
    /// Every input somebody tried to publish.
    tried: BTreeSet<u64>,
    /// The inputs with a transaction that was answered `committed` or `committing`.
    committed: BTreeSet<u64>,
    /// The ids of the transactions of each input, for the message of a failure.
    ids: BTreeMap<u64, Vec<String>>,
}

struct Run {
    cluster: Arc<TestCluster>,
    seen: Mutex<Seen>,
    /// Counts the calls that ended, so a fault lasts for an amount of work and not for a time.
    ticks: AtomicU64,
    next: AtomicU64,
    publishing: AtomicBool,
    working: AtomicBool,
}

impl Run {
    fn seen(&self) -> std::sync::MutexGuard<'_, Seen> {
        self.seen.lock().unwrap()
    }

    fn tick(&self) {
        self.ticks.fetch_add(1, Ordering::SeqCst);
    }

    async fn after(&self, ticks: u64) {
        let until = self.ticks.load(Ordering::SeqCst) + ticks;
        eventually("the clients to go on", || {
            self.ticks.load(Ordering::SeqCst) >= until
        })
        .await;
    }
}

async fn publisher(run: Arc<Run>, mut turn: usize) {
    while run.publishing.load(Ordering::SeqCst) {
        turn += 1;
        let node = run.cluster.node(turn % 3 + 1);
        let seq = run.next.fetch_add(1, Ordering::SeqCst);
        run.seen().tried.insert(seq);
        let answer = node
            .client
            .post(node.client_url(&format!("/topics/{INPUT}/messages")))
            .json(&json!({ "seq": seq }))
            .timeout(CALL_TIMEOUT)
            .send()
            .await;
        if answer.is_ok_and(|r| r.status() == 201) {
            run.seen().confirmed.insert(seq);
        }
        run.tick();
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// Commits a transaction, repeated with the same id through the nodes in turn until its outcome is known. `true`: it is
/// committed.
async fn commit(run: &Run, turn: &mut usize, transaction: &Value) -> bool {
    loop {
        *turn += 1;
        let node = run.cluster.node(*turn % 3 + 1);
        let answer = node
            .client
            .post(node.client_url("/transactions"))
            .json(transaction)
            .timeout(CALL_TIMEOUT)
            .send()
            .await;
        run.tick();
        match answer.map(|r| r.status().as_u16()) {
            Ok(200 | 202) => return true,
            // Not yet: the cluster turns the transactions on when every node answers.
            Ok(409) => {
                let id = transaction["id"].as_str().unwrap();
                let status = node
                    .client
                    .get(node.client_url(&format!("/transactions/{id}")))
                    .timeout(CALL_TIMEOUT)
                    .send()
                    .await;
                if let Ok(status) = status
                    && status.status() == 200
                    && let Ok(view) = status.json::<Value>().await
                {
                    return view["status"] != "aborted";
                }
            }
            Ok(400..=428) => return false,
            _ => {}
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// An id of now, by the clock of the cluster, which is not the one of the machine.
fn new_id(cluster: &TestCluster) -> String {
    taba_node::core::id::new_at(cluster.clock.now_millis()).to_string()
}

async fn worker(run: Arc<Run>, mut turn: usize) {
    while run.working.load(Ordering::SeqCst) {
        turn += 1;
        let node = run.cluster.node(turn % 3 + 1);
        let answer = node
            .client
            .get(node.client_url(&format!(
                "/topics/{INPUT}/messages?maxMessages=3&visibilityTimeout=5"
            )))
            .timeout(CALL_TIMEOUT)
            .send()
            .await;
        run.tick();
        let messages = match answer {
            Ok(r) if r.status() == 200 => r.json::<Value>().await.unwrap_or_default(),
            _ => Value::Null,
        };
        let messages = messages["messages"].as_array().cloned().unwrap_or_default();
        for message in &messages {
            let seq = message["body"]["seq"].as_u64().unwrap();
            let transaction = json!({
                "id": new_id(&run.cluster),
                "settle": [{
                    "topic": INPUT, "id": message["id"], "receiptToken": message["receiptToken"],
                }],
                "publish": [
                    { "topic": OUTPUT, "body": { "seq": seq } },
                    { "topic": LOG, "groupId": "g", "body": { "seq": seq } },
                ],
            });
            let id = transaction["id"].as_str().unwrap().to_owned();
            run.seen().ids.entry(seq).or_default().push(id);
            if commit(&run, &mut turn, &transaction).await {
                run.seen().committed.insert(seq);
            }
        }
        if messages.is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}

fn fault(rng: &mut Rng, cluster: &TestCluster) -> String {
    let network = &cluster.network;
    let a = rng.below(3) as usize + 1;
    let b = (a + rng.below(2) as usize) % 3 + 1;
    let (ha, hb) = (common::cluster::host_of(a), common::cluster::host_of(b));
    network.heal_all();
    match rng.below(8) {
        0 => "heal everything".to_owned(),
        1 => {
            network.isolate(&ha);
            format!("isolate node {a}")
        }
        2 => {
            network.partition(&ha, &hb);
            format!("partition {a} | {b}")
        }
        3 => {
            network.cut_one_way(&ha, &hb);
            format!("one-way cut {a} -> {b}")
        }
        4 => {
            network.lose_replies(&ha, &hb, true);
            format!("lost replies {a} -> {b}")
        }
        5 => {
            network.set_link_loss(&ha, &hb, 40);
            format!("40% loss {a} -> {b}")
        }
        6 => {
            network.set_delay(Duration::from_millis(15));
            "15 ms delay on every call".to_owned()
        }
        _ => {
            network.set_silent(&ha, true);
            format!("mute node {a}")
        }
    }
}

/// How many different messages of the output queue have each input.
async fn drain_output(run: &Run, outputs: &mut BTreeMap<u64, BTreeSet<String>>) {
    let node = run.cluster.node(1);
    let answer = node
        .client
        .get(node.client_url(&format!(
            "/topics/{OUTPUT}/messages?maxMessages=10&visibilityTimeout=600"
        )))
        .send()
        .await;
    let Ok(answer) = answer else { return };
    let body = answer.json::<Value>().await.unwrap_or_default();
    for message in body["messages"].as_array().into_iter().flatten() {
        let seq = message["body"]["seq"].as_u64().unwrap();
        let id = message["id"].as_str().unwrap().to_owned();
        outputs.entry(seq).or_default().insert(id);
    }
}

/// How many committed records of the stream have each input, from `offset` on.
async fn drain_log(run: &Run, offset: &mut u64, records: &mut BTreeMap<u64, u64>) {
    let node = run.cluster.node(1);
    let answer = node
        .client
        .get(node.client_url(&format!(
            "/topics/{LOG}/messages?partition=0&offset={offset}&maxMessages=100"
        )))
        .send()
        .await;
    let Ok(answer) = answer else { return };
    if answer.status() != 200 {
        return;
    }
    let body = answer.json::<Value>().await.unwrap_or_default();
    for record in body["messages"].as_array().into_iter().flatten() {
        *records
            .entry(record["body"]["seq"].as_u64().unwrap())
            .or_default() += 1;
    }
    *offset = body["nextOffset"].as_u64().unwrap_or(*offset);
}

/// Reads both until a read finds nothing new.
async fn drain(
    run: &Run,
    outputs: &mut BTreeMap<u64, BTreeSet<String>>,
    offset: &mut u64,
    records: &mut BTreeMap<u64, u64>,
) {
    loop {
        let before = (outputs.len(), *offset);
        drain_output(run, outputs).await;
        drain_log(run, offset, records).await;
        if before == (outputs.len(), *offset) {
            return;
        }
    }
}

/// What became of the transactions of an input and where it is in the stream now, on a second reading of all of it.
async fn diagnosis(run: &Run, seq: u64) -> String {
    let mut out = String::new();
    let ids = run.seen().ids.get(&seq).cloned().unwrap_or_default();
    for id in ids {
        for number in 1..=3 {
            let node = run.cluster.node(number);
            let answer = node
                .client
                .get(node.client_url(&format!("/transactions/{id}")))
                .send()
                .await;
            let text = match answer {
                Ok(answer) => answer.text().await.unwrap_or_default(),
                Err(e) => e.to_string(),
            };
            out.push_str(&format!("  input {seq}, node {number}: {text}\n"));
        }
    }
    let (mut offset, mut records) = (0, BTreeMap::new());
    loop {
        let before = offset;
        drain_log(run, &mut offset, &mut records).await;
        if offset == before {
            break;
        }
    }
    let found = records.get(&seq).copied().unwrap_or(0);
    out.push_str(&format!(
        "  read again up to {offset}: {found} in the stream\n"
    ));
    out
}

async fn run(seed: u64) {
    let cluster = Arc::new(TestCluster::start_with(3, CONFIG).await);
    settled(&cluster).await;
    common::cluster::create_queue(cluster.node(1), INPUT).await;
    common::cluster::create_queue(cluster.node(1), OUTPUT).await;
    let stream = cluster
        .node(1)
        .client
        .post(cluster.node(1).client_url("/topics"))
        .json(&json!({ "name": LOG, "type": "stream", "partitions": 1 }))
        .send()
        .await
        .unwrap();
    assert_eq!(stream.status(), 201);
    cluster.network.seed_links(seed);

    let run = Arc::new(Run {
        cluster: cluster.clone(),
        seen: Mutex::default(),
        ticks: AtomicU64::new(0),
        next: AtomicU64::new(0),
        publishing: AtomicBool::new(true),
        working: AtomicBool::new(true),
    });
    let publishers: Vec<_> = (0..2)
        .map(|n| tokio::spawn(publisher(run.clone(), n)))
        .collect();
    let workers: Vec<_> = (0..4)
        .map(|n| tokio::spawn(worker(run.clone(), n)))
        .collect();

    // The first transaction turns the coordinators on, which needs every node.
    eventually("a transaction to be committed", || {
        !run.seen().committed.is_empty()
    })
    .await;
    let mut rng = Rng::new(seed);
    let mut faults = Vec::new();
    for _ in 0..FAULTS {
        faults.push(fault(&mut rng, &cluster));
        run.after(60 + rng.below(100)).await;
    }

    run.publishing.store(false, Ordering::SeqCst);
    for task in publishers {
        task.await.expect("publisher");
    }
    cluster.network.heal_all();
    // Every confirmed input reaches the output; what a fault left delivered comes back when its invisibility ends.
    let mut outputs = BTreeMap::new();
    let mut records = BTreeMap::new();
    let mut offset = 0;
    let end = tokio::time::Instant::now() + Duration::from_secs(common::cluster::WAIT);
    loop {
        drain(&run, &mut outputs, &mut offset, &mut records).await;
        let done = {
            let seen = run.seen();
            let all = |has: &dyn Fn(&u64) -> bool| {
                seen.confirmed.iter().all(has) && seen.committed.iter().all(has)
            };
            all(&|s| outputs.contains_key(s)) && all(&|s| records.contains_key(s))
        };
        if done || tokio::time::Instant::now() > end {
            break;
        }
        cluster.clock.jump(Duration::from_secs(8));
        run.after(20).await;
    }
    run.working.store(false, Ordering::SeqCst);
    for task in workers {
        task.await.expect("worker");
    }
    // What the last transactions wrote: until a read finds nothing new.
    drain(&run, &mut outputs, &mut offset, &mut records).await;

    let mut wrong = Vec::new();
    {
        let seen = run.seen();
        eprintln!(
            "seed {seed}: {} confirmed, {} committed, {} outputs, {} records, faults {faults:?}",
            seen.confirmed.len(),
            seen.committed.len(),
            outputs.len(),
            records.len()
        );
        assert!(!seen.confirmed.is_empty() && !seen.committed.is_empty());
        for seq in &seen.tried {
            let queue = outputs.get(seq).map_or(0, BTreeSet::len);
            let log = records.get(seq).copied().unwrap_or(0);
            let must = seen.confirmed.contains(seq) || seen.committed.contains(seq);
            // One publication that was not answered may be in the queue or not, but whole or not at all.
            if queue as u64 != log || queue > 1 || (must && queue != 1) {
                wrong.push((
                    *seq,
                    format!("input {seq}: {queue} in the queue, {log} in the stream"),
                ));
            }
        }
    }
    let mut trail = String::new();
    for seq in wrong.iter().take(3).map(|(seq, _)| seq) {
        trail.push_str(&diagnosis(&run, *seq).await);
    }
    drop(run);
    let cluster = Arc::into_inner(cluster).expect("the clients ended");
    cluster.shutdown().await;
    assert!(
        wrong.is_empty(),
        "seed {seed}: {:#?}\n{trail}\nfaults: {faults:#?}",
        wrong.iter().map(|(_, text)| text).collect::<Vec<_>>()
    );
}

/// UC: UC-TRX-024
#[tokio::test]
async fn seed_1_applies_every_transaction_once_and_whole() {
    run(1).await;
}

/// UC: UC-TRX-024
#[tokio::test]
async fn seed_2_applies_every_transaction_once_and_whole() {
    run(2).await;
}

/// UC: UC-TRX-024
#[tokio::test]
async fn seed_3_applies_every_transaction_once_and_whole() {
    run(3).await;
}

/// The nightly sweep, as in `tests/chaos.rs`: `TABA_CHAOS_SEEDS=1..200`. Without the variable it does nothing.
///
/// UC: UC-TRX-024
#[tokio::test]
async fn a_range_of_seeds_applies_every_transaction_once_and_whole() {
    let Ok(range) = std::env::var("TABA_CHAOS_SEEDS") else {
        return;
    };
    let (from, to) = range
        .split_once("..")
        .and_then(|(a, b)| Some((a.parse::<u64>().ok()?, b.parse::<u64>().ok()?)))
        .expect("TABA_CHAOS_SEEDS is `from..to`");
    for seed in from..to {
        run(seed).await;
    }
}

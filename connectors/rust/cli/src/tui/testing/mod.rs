//! Helpers for the tests of the interface: a model with the defaults, scripted replies, and a way to feed it
//! keys and clock ticks and look at the effects it asks for.

use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::Terminal;
use taba_client::{Error, Reply};

use crate::tui::api::ApiCall;
use crate::tui::effect::Effect;
use crate::tui::i18n::Lang;
use crate::tui::model::{Model, Options};
use crate::tui::msg::Msg;
use crate::tui::theme::Theme;
use crate::tui::update::update;

pub const NODE_A: &str = "01a13640-0000-7000-8000-000000000001";
pub const NODE_B: &str = "01a13640-0000-7000-8000-000000000002";
pub const NODE_C: &str = "01a13640-0000-7000-8000-000000000003";

pub fn options(lang: Lang) -> Options {
    Options {
        lang,
        theme: Theme::default(),
        profile: "prod".to_owned(),
        url: "https://taba.example:8080".to_owned(),
        retention_secs: 3600,
        interval_secs: 5,
        profiles: crate::profile::ConfigFile::default(),
        choose_profile: false,
    }
}

pub fn me_root() -> &'static str {
    r#"{"authEnabled":true,"root":true,"id":null,"name":"root","permissions":["publish","consume","create","admin"],"topicPrefixes":[]}"#
}

pub fn me_plain() -> &'static str {
    r#"{"authEnabled":true,"root":false,"id":"x","name":"app","permissions":["publish"],"topicPrefixes":["app."]}"#
}

fn node_status(id: &str, used: u64, drain: &str, rejected: u32) -> String {
    format!(
        r#"{{"nodeId":"{id}","reachable":true,"status":{{"nodeId":"{id}","version":"1.4.0","clusterName":"prod-eu","mode":"production","state":"active","drainState":"{drain}","startedAt":"2026-10-15T08:00:00.000Z","collectedAt":"2026-10-15T12:00:00.000Z","storage":{{"memoryUsedBytes":{used},"memoryLimitBytes":1073741824,"memoryMessages":1200,"diskMessages":340000,"diskFreeBytes":53687091200}},"signals":{{"membersVersion":7,"quorumAvailable":true,"channels":2,"syncingBlocks":0,"blocksBelowReplication":0,"blocksBelowQuorum":0,"frozenNodes":0}},"runtime":{{"activeRequests":3.0,"rateLimitRejected":{rejected}.0,"channelRttP95Seconds":0.0123}}}}}}"#
    )
}

/// `GET /cluster/status` of three nodes; with `partial` the third did not answer.
pub fn status_json(partial: bool) -> String {
    let third = if partial {
        format!(r#"{{"nodeId":"{NODE_C}","reachable":false,"status":null}}"#)
    } else {
        node_status(NODE_C, 100_000_000, "active", 0)
    };
    let (conditions, worst, missing) = if partial {
        (
            r#"[{"condition":"member-unreachable","severity":"warning"}]"#,
            "member-unreachable",
            format!(r#"[{{"nodeId":"{NODE_C}","reason":"timeout"}}]"#),
        )
    } else {
        ("[]", "ok", "[]".to_owned())
    };
    format!(
        r#"{{"scope":"cluster","collectedAt":"2026-10-15T12:00:00.000Z","partial":{partial},"missingNodes":{missing},"worstCondition":"{worst}","conditions":{conditions},"summary":{{"members":{{"active":3}},"membersVersion":7,"quorumAvailable":true,"syncingBlocks":0}},"nodes":[{a},{b},{third}]}}"#,
        a = node_status(NODE_A, 805_306_368, "active", 5),
        b = node_status(NODE_B, 214_748_364, "active", 0),
    )
}

pub fn nodes_json() -> String {
    format!(
        r#"{{"collectedAt":"2026-10-15T12:00:00.000Z","membersVersion":7,"partial":false,"missingNodes":[],"items":[{{"nodeId":"{NODE_A}","self":true,"reachable":true,"state":"active","drainState":"active","version":"1.4.0","memberState":"active"}},{{"nodeId":"{NODE_B}","self":false,"reachable":true,"state":"active","drainState":"active","version":"1.4.0","memberState":"active"}}]}}"#
    )
}

/// `GET /nodes/{nodeId}/gateways`: SQS on and serving, the other three off (`gateway.*.enabled` false).
pub fn gateways_json(node: &str) -> String {
    gateways_json_at(node, 0, 340, 2)
}

/// The same gateways with the counters of the moment: `connections` open, and the totals of `requests` and
/// `errors`, which the charts turn into a rate out of two consecutive readings.
pub fn gateways_json_at(node: &str, connections: u64, requests: u64, errors: u64) -> String {
    format!(
        r#"{{"nodeId":"{node}","collectedAt":"2026-10-15T12:00:00.000Z","gateways":[{{"protocol":"sqs","enabled":true,"port":9324,"connections":{connections},"connectionsTotal":12,"connectionsClosed":11,"connectionsRefused":1,"requests":{requests},"errors":{errors}}},{{"protocol":"sns","enabled":false,"port":null,"connections":0,"connectionsTotal":0,"connectionsClosed":0,"connectionsRefused":0,"requests":0,"errors":0}},{{"protocol":"amqp","enabled":false,"port":null,"connections":0,"connectionsTotal":0,"connectionsClosed":0,"connectionsRefused":0,"requests":0,"errors":0}},{{"protocol":"kafka","enabled":false,"port":null,"connections":0,"connectionsTotal":0,"connectionsClosed":0,"connectionsRefused":0,"requests":0,"errors":0}}]}}"#
    )
}

/// The same two nodes as [`nodes_json`], with the second one out.
pub fn nodes_out_json() -> String {
    format!(
        r#"{{"collectedAt":"2026-10-15T12:00:00.000Z","membersVersion":7,"partial":false,"missingNodes":[],"items":[{{"nodeId":"{NODE_A}","self":true,"reachable":true,"state":"active","drainState":"active","version":"1.4.0","memberState":"active"}},{{"nodeId":"{NODE_B}","self":false,"reachable":false,"state":"active","drainState":"active","version":"1.4.0","memberState":"active"}}]}}"#
    )
}

/// `GET /tokens`: one that never expires, one that expires in three days and one that already expired.
pub fn tokens_json() -> &'static str {
    r#"{"items":[{"id":"0191f3a2-7c1e-7000-8000-00000000000a","name":"orders-app","permissions":["publish","consume"],"topicPrefixes":["orders."],"createdAt":"2026-10-01T10:00:00Z","expiresAt":null},{"id":"0191f3a2-7c1e-7000-8000-00000000000b","name":"billing","permissions":["admin"],"topicPrefixes":[],"createdAt":"2026-10-10T10:00:00Z","expiresAt":"2026-10-18T00:00:00Z"},{"id":"0191f3a2-7c1e-7000-8000-00000000000c","name":"old-batch","permissions":["consume"],"topicPrefixes":["batch.","etl."],"createdAt":"2026-09-01T10:00:00Z","expiresAt":"2026-10-01T00:00:00Z"}]}"#
}

pub fn topics_json() -> &'static str {
    r#"{"items":[{"id":"01a1-1","name":"orders","type":"queue","fifo":true,"volatile":false,"tags":{"team":"shop"},"createdAt":"2026-10-01T10:00:00Z","maxDeliveries":null,"maxMessageBytes":null,"ttl":3600,"effective":{"maxDeliveries":10,"maxMessageBytes":5242880,"ttl":3600}},{"id":"01a1-2","name":"orders-dead-letter","type":"queue","deadLetter":true,"source":"orders","fifo":false,"volatile":false,"tags":{},"createdAt":"2026-10-01T10:00:00Z"},{"id":"01a1-3","name":"fanout","type":"distributor","prefixes":["orders","billing"],"tags":{},"createdAt":"2026-10-12T10:00:00Z"},{"id":"01a1-4","name":"replies","type":"queue","volatile":true,"fifo":false,"idleTimeout":600,"tags":{},"createdAt":"2026-10-14T10:00:00Z","effective":{"maxDeliveries":10,"maxMessageBytes":5242880,"ttl":1209600}}]}"#
}

/// `GET /topics` with a stream of six partitions (`events`, which `/stats/topics` does not list) next to a queue.
pub fn topics_with_stream_json() -> &'static str {
    r#"{"items":[{"id":"01a1-5","name":"events","type":"stream","partitions":6,"maxMessageBytes":null,"ttl":604800,"maxBytes":10737418240,"cleanupPolicy":"delete","localTtl":null,"localMaxBytes":null,"tags":{"team":"data"},"createdAt":"2026-10-15T10:00:00Z","effective":{"maxMessageBytes":5242880,"ttl":604800}},{"id":"01a1-1","name":"orders","type":"queue","fifo":true,"volatile":false,"tags":{"team":"shop"},"createdAt":"2026-10-01T10:00:00Z","maxDeliveries":null,"maxMessageBytes":null,"ttl":3600,"effective":{"maxDeliveries":10,"maxMessageBytes":5242880,"ttl":3600}}]}"#
}

pub fn topic_stats_json() -> &'static str {
    r#"{"items":[{"name":"fanout"},{"name":"orders","depth":1500,"publishRate":12.5,"consumeRate":3.0,"oldestAge":125.0,"worstCondition":"backlog","conditions":[{"condition":"backlog","severity":"warning"}]},{"name":"orders-dead-letter","depth":0,"publishRate":0.0,"consumeRate":0.0,"worstCondition":"ok","conditions":[]},{"name":"replies","depth":7,"publishRate":0.2,"consumeRate":0.2,"oldestAge":3.0,"worstCondition":"ok","conditions":[]}],"partial":false}"#
}

/// One reading of `orders` for its charts; `step` makes the numbers grow so the lines are not flat.
pub fn topic_sample_json(step: u64) -> String {
    format!(
        r#"{{"name":"orders","visibleMessages":{},"invisibleMessages":{},"depth":{},"publishRate":{:.1},"consumeRate":{:.1},"ackRate":{:.1},"oldestAge":{},"topGroups":[{{"groupId":"customer-17","messages":900,"oldestAge":{}}},{{"groupId":"customer-4","messages":300,"oldestAge":{}}}],"partial":false}}"#,
        1000 + step * 200,
        20 + step * 5,
        1020 + step * 205,
        10.0 + step as f64,
        6.0 + step as f64 * 0.5,
        5.5 + step as f64 * 0.5,
        120 + step * 30,
        100 + step * 25,
        30 + step * 4
    )
}

/// `GET /topics/orders/messages` answering `count` messages, `m1`, `m2`, ...
pub fn messages_json(count: u32) -> String {
    let items: Vec<String> = (1..=count)
        .map(|n| {
            format!(
                r#"{{"id":"01a1-m{n}","body":{{"order":{n},"total":19.9}},"contentType":"application/json","receiptToken":"rt-{n}","deliveryCount":1,"publishedAt":"2026-10-16T10:00:00.000Z","invisibleUntil":"2026-10-16T10:00:30.000Z","groupId":"customer-{n}"}}"#
            )
        })
        .collect();
    format!(r#"{{"messages":[{}]}}"#, items.join(","))
}

/// One page of a plain read of a stream: `count` records of `partition` from offset `from`, each with a key and two
/// headers; `nextOffset` is the one after the last.
pub fn stream_page_json(partition: u32, from: u64, count: u64) -> String {
    let items: Vec<String> = (from..from + count)
        .map(|offset| {
            format!(
                r#"{{"id":"01a1-r{offset}","body":{{"click":{offset}}},"contentType":"application/json","groupId":"user-{offset}","partition":{partition},"offset":{offset},"headers":{{"trace":"t-{offset}","source":"web"}},"publishedAt":"2026-10-16T10:00:00.000Z"}}"#
            )
        })
        .collect();
    format!(
        r#"{{"messages":[{}],"partition":{partition},"nextOffset":{}}}"#,
        items.join(","),
        from + count
    )
}

/// `GET /topics/events/partitions` of the stream `events` (6 partitions, three nodes): partition `p` ends at
/// `100 * (p + 1)` and keeps from `10 * p`; the group `billing` is 7 behind in each partition, `audit` is caught up
/// and `late` only read partition 0. The partition in `unanswered` came without offsets (its primary did not answer).
pub fn partitions_json(unanswered: Option<u32>) -> String {
    grown_partitions_json(unanswered, 0)
}

/// The same stream after `grown` more records per partition step: partition `p` ends at `(100 + grown) * (p + 1)`
/// and `billing` is `7 + grown / 10` behind in each partition.
pub fn grown_partitions_json(unanswered: Option<u32>, grown: u64) -> String {
    let nodes = [
        "7f3a9c2e-0000-4000-8000-000000000001",
        "b81d44f0-0000-4000-8000-000000000002",
        "c9e05a17-0000-4000-8000-000000000003",
    ];
    let items: Vec<String> = (0u32..6)
        .map(|p| {
            let at = |i: u32| nodes[((p + i) % 3) as usize];
            let owners = format!(
                r#""primary":"{}","replicas":["{}","{}"]"#,
                at(0),
                at(1),
                at(2)
            );
            if unanswered == Some(p) {
                return format!(
                    r#"{{"partition":{p},{owners},"startOffset":null,"endOffset":null,"groups":{{}}}}"#
                );
            }
            let end = (100 + grown) * u64::from(p + 1);
            let billing = 7 + grown / 10;
            let late = if p == 0 {
                r#","late":{"committed":40,"lag":60}"#
            } else {
                ""
            };
            format!(
                r#"{{"partition":{p},{owners},"startOffset":{},"endOffset":{end},"groups":{{"audit":{{"committed":{end},"lag":0}},"billing":{{"committed":{},"lag":{billing}}}{late}}}}}"#,
                10 * u64::from(p),
                end - billing
            )
        })
        .collect();
    format!(r#"{{"partitions":[{}]}}"#, items.join(","))
}

/// A publication to `invoices`.
pub fn invoice() -> crate::tui::api::PublishSpec {
    crate::tui::api::PublishSpec {
        topic: "invoices".to_owned(),
        body: br#"{"invoice":1}"#.to_vec(),
        content_type: "application/json".to_owned(),
        group_id: None,
        deduplication_id: None,
        partition: None,
        headers: Vec::new(),
    }
}

/// `GET /transactions`: one of a Kafka producer still open, and three that ended, the newest first.
pub fn transactions_json() -> &'static str {
    r#"{"items":[{"id":"payments-1","origin":"kafka","status":"open","startedAt":"2026-10-15T11:59:50.000Z","expiresAt":"2026-10-15T12:00:50.000Z","topics":["events"]},{"id":"0191f3a2-7c1e-7000-8000-0000000000c1","origin":"native","status":"committed","startedAt":"2026-10-15T11:59:40.000Z","topics":["invoices","orders"],"settled":2,"published":1},{"id":"0191f3a2-7c1e-7000-8000-0000000000c2","origin":"native","status":"aborted","startedAt":"2026-10-15T11:59:30.000Z","topics":["orders"],"settled":1,"published":0,"reason":"receipt.invalid"},{"id":"0191f3a2-7c1e-7000-8000-0000000000c3","origin":"amqp","status":"committed","startedAt":"2026-10-15T11:59:20.000Z","topics":["orders"],"settled":0,"published":3}]}"#
}

/// The counters of one node at reading `step`.
fn transaction_metrics(step: u64) -> String {
    format!(
        "# TYPE taba_transactions_total counter\ntaba_transactions_total{{taba_outcome=\"committed\"}} {}\ntaba_transactions_total{{taba_outcome=\"aborted\"}} {}\n",
        1000 + step * step * 20,
        10 + step * 5
    )
}

pub fn ok(body: &str) -> Result<Reply, Error> {
    Ok(Reply {
        status: 200,
        headers: Vec::new(),
        body: body.as_bytes().to_vec(),
        request_id: None,
        recovered: false,
    })
}

pub fn fail(status: u16, code: &str, body: &str) -> Result<Reply, Error> {
    Err(Error {
        status,
        code: code.to_owned(),
        message: format!("{code} happened"),
        request_id: Some("req-1".to_owned()),
        retry_after: None,
        details: None,
        body: body.as_bytes().to_vec(),
    })
}

pub fn offline() -> Result<Reply, Error> {
    Err(Error::from_message("client.network", "connection refused"))
}

pub fn key(code: KeyCode) -> Msg {
    Msg::Key(KeyEvent::new(code, KeyModifiers::NONE))
}

pub fn ch(c: char) -> Msg {
    key(KeyCode::Char(c))
}

/// A model and the log of the effects `update` has asked for.
pub struct Sim {
    pub m: Model,
    pub log: Vec<Effect>,
    wall: i64,
}

impl Sim {
    pub fn new(lang: Lang) -> Sim {
        Sim::with_options(options(lang))
    }

    pub fn with_options(options: Options) -> Sim {
        let mut m = Model::new(options);
        m.new_id = |ms| format!("01a2a35e-a375-7b40-a5df-{ms:012}");
        Sim {
            m,
            log: Vec::new(),
            wall: 1_792_065_600_000,
        }
    }

    pub fn send(&mut self, msg: Msg) -> Vec<Effect> {
        let effects = update(&mut self.m, msg);
        self.log.extend(effects.clone());
        effects
    }

    pub fn press(&mut self, c: char) -> Vec<Effect> {
        self.send(ch(c))
    }

    pub fn code(&mut self, code: KeyCode) -> Vec<Effect> {
        self.send(key(code))
    }

    pub fn tick(&mut self, now: u64) -> Vec<Effect> {
        let wall_ms = self.wall + i64::try_from(now).unwrap_or(0);
        self.send(Msg::Tick { now, wall_ms })
    }

    /// Answers a call effect.
    pub fn answer(&mut self, effect: &Effect, result: Result<Reply, Error>) -> Vec<Effect> {
        let Effect::Call {
            id,
            generation,
            call,
        } = effect
        else {
            panic!("not a call: {effect:?}");
        };
        self.send(Msg::Reply {
            id: *id,
            generation: *generation,
            call: call.clone(),
            result,
        })
    }

    /// Ticks at `now` and returns the one call it asked for (or none).
    pub fn poll(&mut self, now: u64) -> Vec<ApiCall> {
        self.tick(now)
            .into_iter()
            .filter_map(|e| match e {
                Effect::Call { call, .. } => Some(call),
                _ => None,
            })
            .collect()
    }

    /// Opens the session as root with a healthy cluster, at time `1000`.
    pub fn root_with_status(lang: Lang) -> Sim {
        let mut sim = Sim::new(lang);
        let effects = sim.tick(0);
        sim.answer(&effects[0], ok(me_root()));
        let effects = sim.tick(100);
        sim.answer(&effects[0], ok(&status_json(false)));
        sim
    }

    pub fn with_status_json(lang: Lang, status: &str) -> Sim {
        let mut sim = Sim::new(lang);
        let effects = sim.tick(0);
        sim.answer(&effects[0], ok(me_root()));
        let effects = sim.tick(100);
        sim.answer(&effects[0], ok(status));
        sim
    }

    /// A root session on the Tokens tab with three tokens read (the clock is in October 2026).
    pub fn on_tokens(lang: Lang) -> Sim {
        let mut sim = Sim::root_with_status(lang);
        sim.press('3');
        let effects = sim.tick(1_000);
        let call = effects
            .iter()
            .find(|e| {
                matches!(
                    e,
                    Effect::Call {
                        call: ApiCall::Tokens(None),
                        ..
                    }
                )
            })
            .expect("the tab asks for the tokens")
            .clone();
        sim.answer(&call, ok(tokens_json()));
        sim
    }

    /// A root session on the Gateways tab with the gateways of both nodes of [`nodes_json`] read.
    pub fn on_gateways(lang: Lang) -> Sim {
        let mut sim = Sim::root_with_status(lang);
        sim.press('5');
        sim.read_gateways(&nodes_json());
        sim
    }

    /// Reads the list of nodes and then the gateways of each one that answered, as the tab does on its own.
    /// Returns the nodes it asked about.
    pub fn read_gateways(&mut self, list: &str) -> Vec<String> {
        let is_nodes = |e: &&Effect| {
            matches!(
                e,
                Effect::Call {
                    call: ApiCall::Nodes,
                    ..
                }
            )
        };
        // The list of nodes is read on the first tick of the session, which may be before this tab opens.
        let nodes = self
            .tick(1_000)
            .iter()
            .find(is_nodes)
            .or_else(|| self.log.iter().find(is_nodes))
            .cloned()
            .expect("the tab reads the list of nodes");
        self.answer(&nodes, ok(list));
        let effects = self.tick(2_000);
        let mut asked = Vec::new();
        for effect in &effects {
            let Effect::Call {
                call: ApiCall::Gateways(node),
                ..
            } = effect
            else {
                continue;
            };
            asked.push(node.clone());
            self.answer(effect, ok(&gateways_json(node)));
        }
        asked
    }

    /// The charts of the gateways of the first node, opened with `g`, after five readings 5 s apart with the
    /// counters of SQS moving (the node has 3 connections open, and 20 requests and 0.2 errors per second).
    pub fn on_gateway_charts(lang: Lang) -> Sim {
        let mut sim = Sim::on_gateways(lang);
        sim.press('g');
        for (step, now) in [7_000u64, 12_000, 17_000, 22_000, 27_000]
            .into_iter()
            .enumerate()
        {
            let asked: Vec<Effect> = sim
                .tick(now)
                .into_iter()
                .filter(|e| {
                    matches!(
                        e,
                        Effect::Call {
                            call: ApiCall::Gateways(_),
                            ..
                        }
                    )
                })
                .collect();
            for effect in asked {
                let Effect::Call {
                    call: ApiCall::Gateways(node),
                    ..
                } = &effect
                else {
                    continue;
                };
                let step = step as u64;
                sim.answer(
                    &effect,
                    ok(&gateways_json_at(
                        &node.clone(),
                        3,
                        440 + step * 100,
                        3 + step,
                    )),
                );
            }
        }
        sim
    }

    /// A root session on the Topics tab with its topics and their numbers read.
    pub fn on_topics(lang: Lang) -> Sim {
        Sim::on_topics_with(lang, topics_json())
    }

    /// The same Topics tab, with another list of topics (the numbers are the same).
    pub fn on_topics_with(lang: Lang, topics: &str) -> Sim {
        let mut sim = Sim::root_with_status(lang);
        sim.press('2');
        let effects = sim.tick(1_000);
        for effect in &effects {
            let Effect::Call { call, .. } = effect else {
                continue;
            };
            match call {
                ApiCall::Topics(None) => {
                    sim.answer(effect, ok(topics));
                }
                ApiCall::TopicStats(None) => {
                    sim.answer(effect, ok(topic_stats_json()));
                }
                _ => {}
            }
        }
        sim
    }

    /// The charts of the queue `orders` after five readings, 5 s apart, the last at 22 s.
    pub fn on_topic_charts(lang: Lang) -> Sim {
        let mut sim = Sim::on_topics(lang);
        sim.press('j');
        sim.press('g');
        for (step, now) in [2_000u64, 7_000, 12_000, 17_000, 22_000]
            .into_iter()
            .enumerate()
        {
            let effects = sim.tick(now);
            let asked = effects.iter().find(|e| {
                matches!(
                    e,
                    Effect::Call {
                        call: ApiCall::TopicDetail(_),
                        ..
                    }
                )
            });
            let effect = asked.expect("the charts ask for a reading").clone();
            sim.answer(&effect, ok(&topic_sample_json(step as u64)));
        }
        sim
    }

    /// The Messages view of the queue `orders`, opened with `x` from the list; nothing was read yet.
    pub fn on_topic_messages(lang: Lang) -> Sim {
        let mut sim = Sim::on_topics(lang);
        sim.press('j');
        sim.press('x');
        sim
    }

    /// The Messages view of the stream `events` (6 partitions), the first of its list.
    pub fn on_stream_messages(lang: Lang) -> Sim {
        let mut sim = Sim::on_topics_with(lang, topics_with_stream_json());
        sim.press('x');
        sim
    }

    /// The Partitions view of the stream `events`, opened with `t` from the list, after one reading at 2 s.
    pub fn on_stream_partitions(lang: Lang, unanswered: Option<u32>) -> Sim {
        let mut sim = Sim::on_topics_with(lang, topics_with_stream_json());
        sim.press('t');
        let effects = sim.tick(2_000);
        let asked = effects
            .iter()
            .find(|e| {
                matches!(
                    e,
                    Effect::Call {
                        call: ApiCall::TopicPartitions(_),
                        ..
                    }
                )
            })
            .expect("the view asks for the partitions")
            .clone();
        sim.answer(&asked, ok(&partitions_json(unanswered)));
        sim
    }

    /// `g` on the stream `events`: two readings of its partitions about 5 s apart, in which partition `p` grew by
    /// `50 * (p + 1)` records (1050 in all) and the lag of `billing` by 5 in each partition.
    pub fn on_stream_charts(lang: Lang) -> Sim {
        let mut sim = Sim::on_topics_with(lang, topics_with_stream_json());
        sim.press('g');
        sim.read_partitions_twice();
        sim
    }

    /// The list of topics on the stream `events`, with the same two readings of its partitions in the strip.
    pub fn on_stream_strip(lang: Lang) -> Sim {
        let mut sim = Sim::on_topics_with(lang, topics_with_stream_json());
        sim.read_partitions_twice();
        sim
    }

    fn read_partitions_twice(&mut self) {
        for (now, grown) in [(2_000, 0), (7_100, 50)] {
            let effects = self.tick(now);
            let asked = effects
                .iter()
                .find(|e| {
                    matches!(
                        e,
                        Effect::Call {
                            call: ApiCall::TopicPartitions(_),
                            ..
                        }
                    )
                })
                .expect("the charts ask for the partitions")
                .clone();
            self.answer(&asked, ok(&grown_partitions_json(None, grown)));
        }
    }

    /// A transaction on the queue `orders` with `m1` to acknowledge, `m2` to return and a message to `invoices`: the
    /// four messages were read with the hold of a transaction, at 1 s.
    pub fn with_transaction(lang: Lang) -> Sim {
        let mut sim = Sim::on_topic_messages(lang);
        sim.press('T');
        sim.code(KeyCode::Esc);
        sim.press('r');
        sim.code(KeyCode::Enter);
        let effects = sim.code(KeyCode::Enter);
        sim.answer(&effects[0], ok(&messages_json(4)));
        sim.press('a');
        sim.press('j');
        sim.press('v');
        crate::tui::screens::transactions::add_publication(&mut sim.m, invoice());
        sim
    }

    /// A root session on the Transactions tab, with its list and two readings of the counters of each node.
    pub fn on_transactions(lang: Lang) -> Sim {
        let mut sim = Sim::root_with_status(lang);
        sim.press('6');
        // The list of nodes was asked for on the first tick of the session.
        let nodes = sim.log.iter().find(|e| {
            matches!(
                e,
                Effect::Call {
                    call: ApiCall::Nodes,
                    ..
                }
            )
        });
        if let Some(nodes) = nodes.cloned() {
            sim.answer(&nodes, ok(&nodes_json()));
        }
        for (step, now) in [1_000u64, 6_100, 11_200, 16_300].into_iter().enumerate() {
            for effect in sim.tick(now) {
                let Effect::Call { call, .. } = &effect else {
                    continue;
                };
                match call {
                    ApiCall::Nodes => sim.answer(&effect, ok(&nodes_json())),
                    ApiCall::Transactions => sim.answer(&effect, ok(transactions_json())),
                    ApiCall::NodeMetrics(_) => {
                        sim.answer(&effect, ok(&transaction_metrics(step as u64)))
                    }
                    _ => continue,
                };
            }
        }
        sim
    }

    pub fn plain_with_nodes(lang: Lang) -> Sim {
        let mut sim = Sim::new(lang);
        let effects = sim.tick(0);
        sim.answer(&effects[0], ok(me_plain()));
        let effects = sim.tick(100);
        assert_eq!(effects.len(), 1, "{effects:?}");
        sim.answer(&effects[0], ok(&nodes_json()));
        sim
    }
}

/// The screen as text, each line without the spaces of its end.
pub fn render(m: &Model, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|f| crate::tui::view::view(f, m)).unwrap();
    let buffer = terminal.backend().buffer().clone();
    let mut lines = Vec::new();
    for y in 0..buffer.area.height {
        let mut line = String::new();
        for x in 0..buffer.area.width {
            line.push_str(buffer[(x, y)].symbol());
        }
        lines.push(line.trim_end().to_owned());
    }
    lines.join("\n") + "\n"
}

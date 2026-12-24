//! The replies of the transaction routes (doc 55): what became of one, and the list of the last ones.

use taba_client::json::Fields;

use super::{fields, items, texts, whole};
use crate::tui::i18n::parse_instant;

/// Where a transaction is, in the words of the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TxnStatus {
    /// Kafka only: its producer has not ended it yet.
    Open,
    Committing,
    Aborting,
    Committed,
    Aborted,
}

impl TxnStatus {
    fn parse(text: &str) -> TxnStatus {
        match text {
            "open" => TxnStatus::Open,
            "aborting" => TxnStatus::Aborting,
            "committed" => TxnStatus::Committed,
            "aborted" => TxnStatus::Aborted,
            _ => TxnStatus::Committing,
        }
    }

    /// The last part of its catalog keys.
    pub fn word(self) -> &'static str {
        match self {
            TxnStatus::Open => "open",
            TxnStatus::Committing => "committing",
            TxnStatus::Aborting => "aborting",
            TxnStatus::Committed => "committed",
            TxnStatus::Aborted => "aborted",
        }
    }

    pub fn in_progress(self) -> bool {
        matches!(
            self,
            TxnStatus::Open | TxnStatus::Committing | TxnStatus::Aborting
        )
    }
}

/// An item of the list, `GET /transactions`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxnInfo {
    /// The `id`, or the `transactional.id` of a Kafka producer.
    pub id: String,
    /// `native`, `amqp` or `kafka`.
    pub origin: String,
    pub status: TxnStatus,
    /// Milliseconds since the epoch.
    pub started: Option<i64>,
    pub expires: Option<i64>,
    pub topics: Vec<String>,
    pub settled: Option<u64>,
    pub published: Option<u64>,
    /// The code of the error of the item that did not pass.
    pub reason: Option<String>,
}

pub fn parse_transactions(text: &str) -> Result<Vec<TxnInfo>, String> {
    let f = fields(text)?;
    let instant = |t: &Fields<'_>, name: &str| t.string(name).and_then(|at| parse_instant(&at));
    Ok(items(&f, "items")
        .into_iter()
        .filter_map(|raw| {
            let t = Fields::parse(raw).ok()?;
            Some(TxnInfo {
                id: t.string("id")?,
                origin: t.string("origin").unwrap_or_default(),
                status: TxnStatus::parse(&t.string("status").unwrap_or_default()),
                started: instant(&t, "startedAt"),
                expires: instant(&t, "expiresAt"),
                topics: texts(&t, "topics"),
                settled: whole(&t, "settled"),
                published: whole(&t, "published"),
                reason: t.string("reason"),
            })
        })
        .collect())
}

/// Where a publication went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxnResult {
    pub topic: String,
    pub id: Option<String>,
    pub place: Option<(u64, u64)>,
    /// A distributor: the queues and streams the message reached.
    pub deliveries: Option<Vec<String>>,
}

/// A message the transaction received.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxnSettle {
    pub topic: String,
    pub id: String,
    /// `ack`, `release` or `deadLetter`.
    pub action: String,
}

/// Where it takes a consumer group in a partition of a stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxnMove {
    pub topic: String,
    pub partition: u64,
    pub group: String,
    pub offset: u64,
}

/// What is in a transaction, without the contents of the messages.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TxnItems {
    pub settle: Vec<TxnSettle>,
    /// The topics of the publications an aborted one did not make.
    pub publish: Vec<String>,
    pub offsets: Vec<TxnMove>,
}

impl TxnItems {
    /// `None` when the answer does not have them: that of the commit, or of a node of an earlier version.
    fn parse(f: &Fields<'_>) -> Option<TxnItems> {
        f.raw("settle")?;
        let each = |name: &str| {
            items(f, name)
                .into_iter()
                .filter_map(|raw| Fields::parse(raw).ok())
                .collect::<Vec<_>>()
        };
        Some(TxnItems {
            settle: each("settle")
                .iter()
                .filter_map(|s| {
                    Some(TxnSettle {
                        topic: s.string("topic")?,
                        id: s.string("id")?,
                        action: s.string("action")?,
                    })
                })
                .collect(),
            publish: each("publish")
                .iter()
                .filter_map(|p| p.string("topic"))
                .collect(),
            offsets: each("offsets")
                .iter()
                .filter_map(|o| {
                    Some(TxnMove {
                        topic: o.string("topic")?,
                        partition: whole(o, "partition")?,
                        group: o.string("consumerGroup")?,
                        offset: whole(o, "offset")?,
                    })
                })
                .collect(),
        })
    }
}

/// What did not pass: the item (`settle[0]`), the code and the message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason {
    pub item: String,
    pub code: String,
    pub message: String,
}

impl Reason {
    /// Of `reason` of a transaction (`item`), or of the first of the `details` of an error (`field`).
    fn parse(raw: &str) -> Option<Reason> {
        let f = Fields::parse(raw).ok()?;
        Some(Reason {
            item: f.string("item").or_else(|| f.string("field"))?,
            code: f.string("code").unwrap_or_default(),
            message: f.string("message").unwrap_or_default(),
        })
    }

    /// The first item an error names.
    pub fn of_error(body: &str) -> Option<Reason> {
        let f = fields(body).ok()?;
        Reason::parse(items(&f, "details").first()?)
    }
}

/// `POST /transactions` and `GET /transactions/{id}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxnOutcome {
    pub id: String,
    pub status: TxnStatus,
    pub results: Vec<TxnResult>,
    pub reason: Option<Reason>,
    pub items: Option<TxnItems>,
}

impl TxnOutcome {
    /// How many items there are to go through.
    pub fn count(&self) -> usize {
        self.results.len()
            + self
                .items
                .as_ref()
                .map_or(0, |i| i.settle.len() + i.publish.len() + i.offsets.len())
    }
}

pub fn parse_transaction(text: &str) -> Result<TxnOutcome, String> {
    let f = fields(text)?;
    let results = items(&f, "results")
        .into_iter()
        .filter_map(|raw| {
            let r = Fields::parse(raw).ok()?;
            Some(TxnResult {
                topic: r.string("topic")?,
                id: r.string("id"),
                place: whole(&r, "partition").zip(whole(&r, "offset")),
                deliveries: r.raw("deliveries").map(|_| {
                    items(&r, "deliveries")
                        .into_iter()
                        .filter_map(|d| Fields::parse(d).ok()?.string("topic"))
                        .collect()
                }),
            })
        })
        .collect();
    Ok(TxnOutcome {
        id: f.string("id").ok_or("no id")?,
        status: TxnStatus::parse(&f.string("status").unwrap_or_default()),
        results,
        reason: f.raw("reason").and_then(Reason::parse),
        items: TxnItems::parse(&f),
    })
}

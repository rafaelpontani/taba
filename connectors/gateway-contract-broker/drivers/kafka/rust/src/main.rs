//! The Kafka driver of the broker gateway contract tests in Rust (connectors/gateway-contract-broker/README.md): reads the
//! scenario files and runs each line through rdkafka (librdkafka), the way an application would. Prints one `RESULT` line
//! per scenario line and a `SUMMARY`.
//!
//!     gbdriver --uri kafka://host:9092 --prefix P --lang rust --variant current --cred ok=user:password [--prev LANG] --scenario FILE...

use std::collections::HashMap;
use std::time::{Duration, Instant};

use rdkafka::admin::{
    AdminClient, AdminOptions, AlterConfig, NewPartitions, NewTopic, ResourceSpecifier, TopicReplication,
};
use rdkafka::client::DefaultClientContext;
use rdkafka::config::ClientConfig;
use rdkafka::consumer::{BaseConsumer, CommitMode, Consumer};
use rdkafka::error::{KafkaError, RDKafkaErrorCode};
use rdkafka::message::{Header, Headers, Message, OwnedHeaders};
use rdkafka::producer::{FutureProducer, FutureRecord};
use rdkafka::{Offset, TopicPartitionList};

const TIMEOUT: Duration = Duration::from_secs(15);
/// The rdkafka of Cargo.lock.
const RDKAFKA: &str = "0.38.0";

type Fields = HashMap<String, String>;

enum Failure {
    /// A refusal with the Kafka error name.
    Op(String),
    /// Nothing answers at the bootstrap address.
    Unreachable(String),
}

struct Driver {
    args: HashMap<String, String>,
    user: String,
    pass: String,
    admin: AdminClient<DefaultClientContext>,
    producers: HashMap<String, FutureProducer>,
    fetches: u32,
}

fn code_name(code: RDKafkaErrorCode) -> Failure {
    match code {
        RDKafkaErrorCode::BrokerTransportFailure | RDKafkaErrorCode::AllBrokersDown => {
            return Failure::Unreachable(format!("{code:?}"));
        }
        RDKafkaErrorCode::UnknownTopicOrPartition
        | RDKafkaErrorCode::UnknownTopic
        | RDKafkaErrorCode::UnknownPartition => {
            return Failure::Op("UNKNOWN_TOPIC_OR_PARTITION".into());
        }
        _ => {}
    }
    // The enum in upper snake case: TopicAlreadyExists -> TOPIC_ALREADY_EXISTS.
    let mut name = String::new();
    for (i, c) in format!("{code:?}").chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            name.push('_');
        }
        name.push(c.to_ascii_uppercase());
    }
    Failure::Op(name)
}

fn kafka_error(e: &KafkaError) -> Failure {
    match e.rdkafka_error_code() {
        Some(code) => code_name(code),
        None => Failure::Op(format!("{e}")),
    }
}

fn text(b: Option<&[u8]>) -> String {
    b.map_or_else(|| "-".to_owned(), |b| String::from_utf8_lossy(b).into_owned())
}

fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn pairs(text: &str) -> Vec<(String, String)> {
    text.split(',')
        .filter_map(|p| p.split_once(':'))
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
}

fn num<T: std::str::FromStr>(f: &Fields, k: &str) -> T
where
    T::Err: std::fmt::Debug,
{
    f[k].parse().expect(k)
}

impl Driver {
    fn config(&self) -> ClientConfig {
        let mut c = ClientConfig::new();
        c.set("bootstrap.servers", self.args["uri"].split_once("://").unwrap().1)
            .set("security.protocol", "SASL_PLAINTEXT")
            .set("sasl.mechanism", "PLAIN")
            .set("sasl.username", &self.user)
            .set("sasl.password", &self.pass)
            .set("socket.timeout.ms", "10000")
            .set("log_level", "0");
        c
    }

    fn consumer(&self, group: &str) -> BaseConsumer {
        self.config()
            .set("group.id", group)
            .set("enable.auto.commit", "false")
            .set("auto.offset.reset", "earliest")
            .create()
            .expect("consumer")
    }

    async fn create_topic(&mut self, f: &Fields) -> Result<Fields, Failure> {
        let configs = pairs(f.get("config").map_or("", String::as_str));
        let mut topic = NewTopic::new(&f["name"], num(f, "partitions"), TopicReplication::Fixed(1));
        for (k, v) in &configs {
            topic = topic.set(k, v);
        }
        let results = self
            .admin
            .create_topics(&[topic], &AdminOptions::new().operation_timeout(Some(TIMEOUT)))
            .await
            .map_err(|e| kafka_error(&e))?;
        results[0].clone().map_err(|(_, code)| code_name(code))?;
        Ok(Fields::new())
    }

    async fn describe_topic(&mut self, f: &Fields) -> Result<Fields, Failure> {
        let meta = self
            .admin
            .inner()
            .fetch_metadata(Some(&f["name"]), TIMEOUT)
            .map_err(|e| kafka_error(&e))?;
        let topic = &meta.topics()[0];
        if let Some(e) = topic.error() {
            return Err(code_name(e.into()));
        }
        Ok(Fields::from([("partitions".into(), topic.partitions().len().to_string())]))
    }

    async fn create_partitions(&mut self, f: &Fields) -> Result<Fields, Failure> {
        let results = self
            .admin
            .create_partitions(
                &[NewPartitions::new(&f["name"], num(f, "count"))],
                &AdminOptions::new().operation_timeout(Some(TIMEOUT)),
            )
            .await
            .map_err(|e| kafka_error(&e))?;
        results[0].clone().map_err(|(_, code)| code_name(code))?;
        Ok(Fields::new())
    }

    async fn delete_topic(&mut self, f: &Fields) -> Result<Fields, Failure> {
        let results = self
            .admin
            .delete_topics(&[&f["name"]], &AdminOptions::new().operation_timeout(Some(TIMEOUT)))
            .await
            .map_err(|e| kafka_error(&e))?;
        results[0].clone().map_err(|(_, code)| code_name(code))?;
        Ok(Fields::new())
    }

    async fn produce(&mut self, f: &Fields) -> Result<Fields, Failure> {
        let compression = f.get("compression").cloned().unwrap_or_else(|| "none".into());
        if !self.producers.contains_key(&compression) {
            let producer: FutureProducer = self
                .config()
                .set("acks", "all")
                .set("linger.ms", "0")
                .set("message.timeout.ms", "15000")
                .set("compression.codec", &compression)
                .create()
                .expect("producer");
            self.producers.insert(compression.clone(), producer);
        }
        let value = decode(&f["value"]);
        let mut headers = OwnedHeaders::new();
        for (k, v) in pairs(f.get("headers").map_or("", String::as_str)) {
            headers = headers.insert(Header {
                key: &k,
                value: Some(v.as_bytes()),
            });
        }
        let mut record = FutureRecord::to(&f["topic"])
            .partition(num(f, "partition"))
            .payload(value.as_bytes())
            .headers(headers);
        if let Some(key) = f.get("key") {
            record = record.key(key.as_bytes());
        }
        let delivery = self.producers[&compression]
            .send(record, TIMEOUT)
            .await
            .map_err(|(e, _)| kafka_error(&e))?;
        Ok(Fields::from([("offset".into(), delivery.offset.to_string())]))
    }

    fn poll(c: &BaseConsumer, count: usize, d: Duration) -> Result<Vec<rdkafka::message::OwnedMessage>, Failure> {
        let mut out = Vec::new();
        let deadline = Instant::now() + d;
        while out.len() < count && Instant::now() < deadline {
            match c.poll(Duration::from_millis(500)) {
                Some(Ok(m)) => out.push(m.detach()),
                Some(Err(KafkaError::PartitionEOF(_))) | None => {}
                Some(Err(e)) => return Err(kafka_error(&e)),
            }
        }
        Ok(out)
    }

    async fn fetch(&mut self, f: &Fields) -> Result<Fields, Failure> {
        // librdkafka needs a group id even to read without a group: one of its own, never joined (assign, no commits).
        self.fetches += 1;
        let c = self.consumer(&format!("{}-fetch-{}", self.args["prefix"], self.fetches));
        let mut tpl = TopicPartitionList::new();
        tpl.add_partition_offset(&f["topic"], num(f, "partition"), Offset::Offset(num(f, "offset")))
            .unwrap();
        c.assign(&tpl).map_err(|e| kafka_error(&e))?;
        let records = Self::poll(&c, num(f, "count"), TIMEOUT)?;
        let headers = records.last().and_then(|m| m.headers()).map_or_else(String::new, |h| {
            h.iter()
                .map(|h| format!("{}:{}", h.key, text(h.value)))
                .collect::<Vec<_>>()
                .join(",")
        });
        Ok(Fields::from([
            ("values".into(), records.iter().map(|m| text(m.payload())).collect::<Vec<_>>().join(",")),
            ("keys".into(), records.iter().map(|m| text(m.key())).collect::<Vec<_>>().join(",")),
            ("headers".into(), headers),
        ]))
    }

    async fn list_offset(&mut self, f: &Fields) -> Result<Fields, Failure> {
        let c = self.consumer(&format!("{}-offsets", self.args["prefix"]));
        let (low, high) = c
            .fetch_watermarks(&f["topic"], num(f, "partition"), TIMEOUT)
            .map_err(|e| kafka_error(&e))?;
        let offset = if f["at"] == "earliest" { low } else { high };
        Ok(Fields::from([("offset".into(), offset.to_string())]))
    }

    async fn group_consume(&mut self, f: &Fields) -> Result<Fields, Failure> {
        let c = self.consumer(&f["group"]);
        c.subscribe(&[&f["topic"]]).map_err(|e| kafka_error(&e))?;
        let records = Self::poll(&c, num(f, "count"), 2 * TIMEOUT)?;
        c.commit_consumer_state(CommitMode::Sync).map_err(|e| kafka_error(&e))?;
        let mut values: Vec<String> = records.iter().map(|m| text(m.payload())).collect();
        values.sort();
        Ok(Fields::from([("values".into(), values.join(","))]))
    }

    async fn committed(&mut self, f: &Fields) -> Result<Fields, Failure> {
        let c = self.consumer(&f["group"]);
        let mut tpl = TopicPartitionList::new();
        tpl.add_partition(&f["topic"], num(f, "partition"));
        let got = c.committed_offsets(tpl, TIMEOUT).map_err(|e| kafka_error(&e))?;
        let offset = match got.elements()[0].offset() {
            Offset::Offset(o) => o,
            _ => -1,
        };
        Ok(Fields::from([("offset".into(), offset.to_string())]))
    }

    async fn describe_config(&mut self, f: &Fields) -> Result<Fields, Failure> {
        let results = self
            .admin
            .describe_configs(&[ResourceSpecifier::Topic(&f["topic"])], &AdminOptions::new())
            .await
            .map_err(|e| kafka_error(&e))?;
        let resource = results[0].as_ref().map_err(|code| code_name(*code))?;
        let value = resource
            .get(&f["key"])
            .and_then(|entry| entry.value.clone())
            .unwrap_or_else(|| "-".to_owned());
        Ok(Fields::from([("value".into(), value)]))
    }

    async fn alter_config(&mut self, f: &Fields) -> Result<Fields, Failure> {
        let change = AlterConfig::new(ResourceSpecifier::Topic(&f["topic"])).set(&f["key"], &f["value"]);
        let results = self
            .admin
            .alter_configs(&[change], &AdminOptions::new())
            .await
            .map_err(|e| kafka_error(&e))?;
        results[0].as_ref().map_err(|(_, code)| code_name(*code))?;
        Ok(Fields::new())
    }

    async fn list_groups(&mut self, f: &Fields) -> Result<Fields, Failure> {
        let list = self
            .admin
            .inner()
            .fetch_group_list(None, TIMEOUT)
            .map_err(|e| kafka_error(&e))?;
        let listed = list.groups().iter().any(|g| g.name() == f["group"]);
        Ok(Fields::from([("listed".into(), if listed { "yes" } else { "no" }.to_owned())]))
    }

    async fn describe_group(&mut self, f: &Fields) -> Result<Fields, Failure> {
        let list = self
            .admin
            .inner()
            .fetch_group_list(Some(&f["group"]), TIMEOUT)
            .map_err(|e| kafka_error(&e))?;
        let group = list
            .groups()
            .iter()
            .find(|g| g.name() == f["group"])
            .ok_or_else(|| Failure::Op("GROUP_ID_NOT_FOUND".into()))?;
        Ok(Fields::from([
            ("state".into(), group.state().to_lowercase()),
            ("members".into(), group.members().len().to_string()),
        ]))
    }

    async fn run_op(&mut self, op: &str, f: &Fields) -> Result<Fields, Failure> {
        match op {
            "createTopic" => self.create_topic(f).await,
            "describeTopic" => self.describe_topic(f).await,
            "createPartitions" => self.create_partitions(f).await,
            "deleteTopic" => self.delete_topic(f).await,
            "produce" => self.produce(f).await,
            "fetch" => self.fetch(f).await,
            "listOffset" => self.list_offset(f).await,
            "groupConsume" => self.group_consume(f).await,
            "committed" => self.committed(f).await,
            "describeConfig" => self.describe_config(f).await,
            "alterConfig" => self.alter_config(f).await,
            "listGroups" => self.list_groups(f).await,
            "describeGroup" => self.describe_group(f).await,
            other => Err(Failure::Op(format!("unknown operation {other}"))),
        }
    }

    /// (status, detail) of one line.
    async fn run_line(&mut self, op: &str, f: &Fields, mut expected: Fields) -> (String, String) {
        let want_error = expected.remove("error");
        // Metadata travels to the other parts of a cluster: a describe after a create or a delete may see the old state.
        let eventual = matches!(op, "describeTopic" | "describeConfig" | "listGroups" | "describeGroup");
        let deadline = Instant::now() + if eventual { Duration::from_secs(60) } else { Duration::ZERO };
        loop {
            let detail = match self.run_op(op, f).await {
                Err(Failure::Unreachable(d)) => return ("CONNECT".into(), d),
                Err(Failure::Op(name)) => (Some(&name) != want_error.as_ref()).then(|| format!("error {name}")),
                Ok(_) if want_error.is_some() => Some(format!("expected error {}, it succeeded", want_error.as_ref().unwrap())),
                Ok(got) => compare(op, &expected, &got),
            };
            match detail {
                None => return ("PASS".into(), String::new()),
                Some(d) if Instant::now() >= deadline => return ("FAIL".into(), d),
                Some(_) => tokio::time::sleep(Duration::from_millis(500)).await,
            }
        }
    }

    fn substitute(&self, s: &str) -> String {
        s.replace("{p}", &self.args["prefix"])
            .replace("{lang}", &self.args["lang"])
            .replace("{prev}", self.args.get("prev").map_or("", String::as_str))
    }
}

fn compare(op: &str, expected: &Fields, got: &Fields) -> Option<String> {
    for (k, raw) in expected {
        let mut want = decode(raw);
        if op == "groupConsume" && k == "values" {
            let mut parts: Vec<&str> = want.split(',').collect();
            parts.sort_unstable();
            want = parts.join(",");
        }
        let have = got.get(k).cloned().unwrap_or_default();
        if want != have {
            return Some(format!("{k}: expected '{want}', got '{have}'"));
        }
    }
    None
}

fn fields(text: &str) -> Fields {
    text.split_whitespace()
        .filter_map(|t| t.split_once('='))
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let mut args = HashMap::new();
    let mut files = Vec::new();
    let (mut user, mut pass) = (String::new(), String::new());
    for pair in argv.chunks(2) {
        let (key, value) = (pair[0].trim_start_matches("--"), pair.get(1).cloned().unwrap_or_default());
        match key {
            "cred" => {
                let (name, userpass) = value.split_once('=').unwrap();
                if name == "ok" {
                    let (u, p) = userpass.split_once(':').unwrap();
                    (user, pass) = (u.to_owned(), p.to_owned());
                }
            }
            "scenario" => files.push(value),
            _ => {
                args.insert(key.to_owned(), value);
            }
        }
    }
    let mut c = ClientConfig::new();
    c.set("bootstrap.servers", args["uri"].split_once("://").unwrap().1)
        .set("security.protocol", "SASL_PLAINTEXT")
        .set("sasl.mechanism", "PLAIN")
        .set("sasl.username", &user)
        .set("sasl.password", &pass)
        .set("log_level", "0");
    let admin = c.create().expect("admin");
    let mut driver = Driver { args, user, pass, admin, producers: HashMap::new(), fetches: 0 };
    let mut total: HashMap<String, u32> = HashMap::new();
    for file in &files {
        let content = std::fs::read_to_string(file).expect("scenario");
        let name = std::path::Path::new(file).file_name().unwrap().to_string_lossy().into_owned();
        for (n, line) in content.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let line = driver.substitute(line);
            let (left, right) = line.split_once(" => ").unwrap_or((&line, ""));
            let left = left.trim();
            let (op, rest) = left.split_once(' ').unwrap_or((left, ""));
            let (status, detail) = driver.run_line(op, &fields(rest), fields(right)).await;
            *total.entry(status.clone()).or_default() += 1;
            let detail = if detail.is_empty() { String::new() } else { format!(" :: {detail}") };
            println!("RESULT {status} {name}:{} {op}{detail}", n + 1);
        }
    }
    let (_, version) = rdkafka::util::get_rdkafka_version();
    println!(
        "SUMMARY lang={} variant={} client=rdkafka-{}/librdkafka-{version} pass={} fail={} connect={}",
        driver.args["lang"],
        driver.args.get("variant").map_or("", String::as_str),
        RDKAFKA,
        total.get("PASS").copied().unwrap_or(0),
        total.get("FAIL").copied().unwrap_or(0),
        total.get("CONNECT").copied().unwrap_or(0)
    );
}

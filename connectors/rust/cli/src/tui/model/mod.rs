//! The state of the whole interface (doc 34, section 4): everything the screens show, with no input or output.
//! `update` changes it and `view` only reads it, so both are tested without a terminal or a network.

use std::collections::HashMap;

use taba_client::json::Fields;
use taba_client::Error;

use crate::profile::ConfigFile;
use crate::tui::api::{
    ApiCall, Backup, ClusterStatus, Drain, FlushReport, GatewayInfo, GatewayStatus, Me, Missing,
    Nodes, Reason, ResetTarget, Severity, StopReport, Token, Topic, TopicKind, TopicNumbers,
};
use crate::tui::editor::Editor;
use crate::tui::filter::Filters;
use crate::tui::history::{History, Point, Ring};
use crate::tui::i18n::{self, Lang};
use crate::tui::prom::{self, Metrics};
use crate::tui::screens::transactions::{self, Detail, TransactionsScreen};
use crate::tui::theme::Theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Cluster,
    Topics,
    Tokens,
    Profiles,
    Gateways,
    Transactions,
}

/// The messages are not a tab: they are one of the views of a topic (`Topics › name › Messages`).
pub const TABS: [Tab; 6] = [
    Tab::Cluster,
    Tab::Topics,
    Tab::Tokens,
    Tab::Profiles,
    Tab::Gateways,
    Tab::Transactions,
];

impl Tab {
    pub fn index(self) -> usize {
        TABS.iter().position(|t| *t == self).unwrap_or(0)
    }

    pub fn name_key(self) -> &'static str {
        match self {
            Tab::Cluster => "tab.cluster",
            Tab::Topics => "tab.topics",
            Tab::Tokens => "tab.tokens",
            Tab::Profiles => "tab.profiles",
            Tab::Gateways => "tab.gateways",
            Tab::Transactions => "tab.transactions",
        }
    }
}

/// What the person set at the start: language, look, profile and history.
#[derive(Debug, Clone)]
pub struct Options {
    pub lang: Lang,
    pub theme: Theme,
    pub profile: String,
    pub url: String,
    pub retention_secs: u64,
    pub interval_secs: u64,
    /// The profiles file as it was read: the Profiles tab and the choice of a profile start from it.
    pub profiles: ConfigFile,
    /// Ask which profile to use before connecting (none was given and there is more than one).
    pub choose_profile: bool,
}

/// A node id for tables and messages: its start and its end, since the ids of nodes made together share the
/// start (they are GUID v7, ordered by time).
pub fn short_id(id: &str) -> String {
    let chars: Vec<char> = id.chars().collect();
    if chars.len() <= 12 {
        return id.to_owned();
    }
    let head: String = chars[..4].iter().collect();
    let tail: String = chars[chars.len() - 6..].iter().collect();
    format!("{head}…{tail}")
}

/// The part of a node id that is safe and distinct in a file name: its last eight letters and digits.
pub fn file_tag(id: &str) -> String {
    let kept: Vec<char> = id.chars().filter(char::is_ascii_alphanumeric).collect();
    kept[kept.len().saturating_sub(8)..].iter().collect()
}

/// A failed call, reduced to what the screens show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fail {
    pub status: u16,
    pub code: String,
    pub message: String,
    pub request_id: Option<String>,
    pub retry_after: Option<u64>,
    /// `root` or the permission that was missing (`403 auth.forbidden`).
    pub required: Option<String>,
    /// The first item of the request the error names (`details`).
    pub detail: Option<Box<Reason>>,
}

impl Fail {
    /// The client could not reach the server (no HTTP status).
    pub fn is_offline(&self) -> bool {
        self.status == 0
    }

    pub fn is_denied(&self) -> bool {
        self.status == 401 || self.status == 403
    }
}

impl From<&Error> for Fail {
    fn from(e: &Error) -> Fail {
        let body = String::from_utf8_lossy(&e.body);
        let required = Fields::parse(&body).ok().and_then(|f| f.string("required"));
        Fail {
            status: e.status,
            code: e.code.clone(),
            message: e.message.clone(),
            request_id: e.request_id.clone(),
            retry_after: e.retry_after,
            required,
            detail: Reason::of_error(&body).map(Box::new),
        }
    }
}

/// The longest wait between two tries of a read that keeps failing.
const MAX_BACKOFF_MS: u64 = 30_000;

/// A thing read on a schedule: the last good value, the error of the last try, and when to try again.
/// A failure keeps the value (it becomes *stale*) and backs off (×2 up to 30 s; `Retry-After` is obeyed).
#[derive(Debug, Clone, PartialEq)]
pub struct Feed<T> {
    pub data: Option<T>,
    /// When the last good value arrived (ms since the app opened).
    pub fetched_at: Option<u64>,
    pub error: Option<Fail>,
    pub in_flight: Option<u64>,
    pub next_at: u64,
    pub failures: u32,
}

impl<T> Default for Feed<T> {
    fn default() -> Feed<T> {
        Feed {
            data: None,
            fetched_at: None,
            error: None,
            in_flight: None,
            next_at: 0,
            failures: 0,
        }
    }
}

impl<T> Feed<T> {
    pub fn due(&self, now: u64) -> bool {
        self.in_flight.is_none() && now >= self.next_at
    }

    pub fn ok(&mut self, now: u64, data: T, every_ms: u64) {
        self.data = Some(data);
        self.fetched_at = Some(now);
        self.error = None;
        self.in_flight = None;
        self.failures = 0;
        self.next_at = now + every_ms;
    }

    pub fn fail(&mut self, now: u64, fail: Fail, every_ms: u64) {
        self.failures = self.failures.saturating_add(1);
        let backoff = every_ms
            .saturating_mul(1 << self.failures.min(5))
            .min(MAX_BACKOFF_MS);
        self.next_at = now
            + match fail.retry_after {
                Some(secs) => secs.saturating_mul(1000),
                None => backoff,
            };
        self.error = Some(fail);
        self.in_flight = None;
    }

    /// Old data kept after a failure.
    pub fn is_stale(&self) -> bool {
        self.data.is_some() && self.error.is_some()
    }

    /// Seconds until the next try after a failure.
    pub fn retry_in(&self, now: u64) -> Option<u64> {
        self.error.as_ref()?;
        Some(self.next_at.saturating_sub(now).div_ceil(1000))
    }

    /// Asks for a read at the next tick (`r`).
    pub fn refresh_now(&mut self) {
        self.next_at = 0;
    }

    /// It was asked for (or never read), whatever the schedule says.
    pub fn asked(&self) -> bool {
        self.next_at == 0
    }

    pub fn reset(&mut self) {
        *self = Feed::default();
    }
}

/// An action of a node or the cluster that asks for confirmation first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pending {
    Drain(String),
    Return(String),
    FlushNode(String),
    FlushAll,
    Stop,
    /// The id and the name of the token.
    RevokeToken(String, String),
    RemoveProfile(String),
    /// The name of the topic.
    DeleteTopic(String),
    /// Throws away every message of the topic, on every node.
    Prune(String),
    /// Moves a consumer group of a stream (D347): the stream, the group and where to.
    ResetOffsets(String, String, ResetTarget),
    /// Throws away the transaction being put together; nothing is called.
    DiscardTransaction,
}

impl Pending {
    /// The API call the action makes; removing a profile only touches the file, so it has none.
    pub fn call(&self) -> Option<ApiCall> {
        Some(match self {
            Pending::Drain(id) => ApiCall::DrainStart(id.clone()),
            Pending::Return(id) => ApiCall::DrainCancel(id.clone()),
            Pending::FlushNode(id) => ApiCall::FlushNode(id.clone()),
            Pending::FlushAll => ApiCall::FlushCluster,
            Pending::Stop => ApiCall::StopCluster,
            Pending::RevokeToken(id, _) => ApiCall::TokenRevoke(id.clone()),
            Pending::DeleteTopic(name) => ApiCall::TopicDelete(name.clone()),
            Pending::Prune(name) => ApiCall::Prune(name.clone()),
            Pending::ResetOffsets(topic, group, to) => {
                ApiCall::ResetOffsets(topic.clone(), group.clone(), to.clone())
            }
            Pending::RemoveProfile(_) | Pending::DiscardTransaction => return None,
        })
    }
}

/// A popup that asks to be typed to proceed (stopping the cluster).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Typed {
    pub expected: String,
    pub input: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Confirm {
    pub pending: Pending,
    pub typed: Option<Typed>,
    /// The default is always **Cancel** (TUI-FRM-07).
    pub ok_focused: bool,
}

/// The result of an action, shown in a popup.
#[derive(Debug, Clone, PartialEq)]
pub enum Report {
    Flush(FlushReport),
    Stop(StopReport),
    Failure { call: ApiCall, fail: Fail },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputPurpose {
    ExportCsv {
        node: String,
        series: usize,
    },
    /// The `id` of the transaction to open.
    TransactionFind,
    /// What `f` looks for in the rows of the Messages view (D346).
    MessageFind,
    /// The file the charts of a queue are written to (every line of the three charts).
    ExportTopicCsv,
    /// The file the charts of a node's gateways are written to (one column per protocol).
    ExportGatewayCsv {
        chart: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub purpose: InputPurpose,
    pub value: String,
}

/// What `Enter` opens on an item of a list: the title names the item, and each entry is an action of the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu {
    pub title: String,
    pub items: Vec<crate::tui::keymap::Action>,
    pub selected: usize,
}

/// One popup at a time (TUI-FRM-07); `Esc` closes it.
#[derive(Debug, Clone, PartialEq)]
pub enum Modal {
    /// The actions of the selected item (`Enter` on a list).
    Menu(Menu),
    /// The summary of the selected topic: its numbers, limits and tags.
    TopicSummary,
    /// The selected message of the Messages view, open: its body and what can still be done to it.
    Message,
    Help {
        scroll: u16,
    },
    Palette {
        query: String,
        selected: usize,
    },
    Language {
        selected: usize,
    },
    Confirm(Confirm),
    Report(Report),
    Input(Input),
    /// What a condition means and what to do (`Enter` on a condition).
    Condition(String),
    /// The numbers of one protocol of one node's gateway (`Enter` on a row of the Gateways tab).
    Gateway {
        node: String,
        gateway: GatewayInfo,
    },
    /// Which profile to connect with.
    Profiles {
        selected: usize,
    },
    /// A form: a token or a profile.
    Editor(Editor),
    /// The transaction being put together: its items, to commit or to throw away (`T`).
    Transaction,
    /// What became of a transaction.
    TransactionDetail(Box<Detail>),
    /// The secret of a token that was just created.
    Secret(Secret),
}

/// The secret of a new token, shown once (TUI-TOK-03). It lives only in this popup: never in a notice, a log or an error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Secret {
    pub id: String,
    pub name: String,
    pub token: String,
    /// When it was shown (ms since the app opened); after 30 s it is masked.
    pub shown_at: u64,
    pub copied: bool,
    pub saved: bool,
    /// The person tried to close it without copying or saving it.
    pub warned: bool,
    /// The token this one replaces (a clone), and whether it is to be revoked on closing (default: no).
    pub replaces: Option<(String, String)>,
    pub revoke_old: bool,
}

/// A short message in the footer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub severity: Severity,
    pub text: String,
    pub until: u64,
}

/// What the drain watch is waiting for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    Drained,
    Active,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrainWatch {
    pub node: String,
    pub goal: Goal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClusterView {
    List,
    Detail,
    Monitor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Conditions,
    Nodes,
}

/// The windows of a chart, in minutes (TUI-MON-03).
pub const WINDOWS_MIN: [u64; 5] = [1, 5, 15, 30, 60];

#[derive(Debug, Clone, PartialEq)]
pub struct Monitor {
    /// The chart being shown, an index of `screens::cluster::MON_CHARTS`.
    pub chart: usize,
    pub window: usize,
    /// The instant the chart was frozen at (`Space`).
    pub frozen: Option<u64>,
    /// `true`: the scale starts at zero and ends at the largest value ever seen; `false`: it follows the window.
    pub fixed_scale: bool,
    /// The chart fills the whole screen (`Enter`) instead of sitting next to the list of charts.
    pub full: bool,
}

impl Default for Monitor {
    fn default() -> Monitor {
        Monitor {
            chart: 0,
            window: 1,
            frozen: None,
            fixed_scale: false,
            full: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClusterScreen {
    pub view: ClusterView,
    pub pane: Pane,
    pub condition: usize,
    /// The selected node; kept by id so a reordering does not move the selection.
    pub node: Option<String>,
    pub scroll: u16,
    pub monitor: Monitor,
    pub nodes: Feed<Nodes>,
    pub metrics: Feed<Metrics>,
    pub backup: Feed<Option<Backup>>,
    pub drain: Feed<Drain>,
    pub watch: Option<DrainWatch>,
}

impl Default for ClusterScreen {
    fn default() -> ClusterScreen {
        ClusterScreen {
            view: ClusterView::List,
            pane: Pane::Nodes,
            condition: 0,
            node: None,
            scroll: 0,
            monitor: Monitor::default(),
            nodes: Feed::default(),
            metrics: Feed::default(),
            backup: Feed::default(),
            drain: Feed::default(),
            watch: None,
        }
    }
}

/// How the tokens are ordered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenSort {
    NewestFirst,
    OldestFirst,
    Name,
    Id,
}

impl TokenSort {
    pub fn next(self) -> TokenSort {
        match self {
            TokenSort::NewestFirst => TokenSort::OldestFirst,
            TokenSort::OldestFirst => TokenSort::Name,
            TokenSort::Name => TokenSort::Id,
            TokenSort::Id => TokenSort::NewestFirst,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            TokenSort::NewestFirst => "sort.newest",
            TokenSort::OldestFirst => "sort.oldest",
            TokenSort::Name => "sort.name",
            TokenSort::Id => "sort.id",
        }
    }
}

/// The Tokens tab (doc 34, section 6.5).
#[derive(Debug, Clone, PartialEq)]
pub struct TokensScreen {
    /// Every token the server has, read page by page.
    pub list: Feed<Vec<Token>>,
    /// The tokens of the pages read so far while a read still goes on.
    pub reading: Vec<Token>,
    pub pages: u32,
    /// The selected token, by id.
    pub selected: Option<String>,
    pub sort: TokenSort,
}

impl Default for TokensScreen {
    fn default() -> TokensScreen {
        TokensScreen {
            list: Feed::default(),
            reading: Vec::new(),
            pages: 0,
            selected: None,
            sort: TokenSort::NewestFirst,
        }
    }
}

/// How the topics are ordered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopicSort {
    Name,
    Newest,
    Oldest,
    Depth,
}

impl TopicSort {
    pub fn next(self) -> TopicSort {
        match self {
            TopicSort::Name => TopicSort::Newest,
            TopicSort::Newest => TopicSort::Oldest,
            TopicSort::Oldest => TopicSort::Depth,
            TopicSort::Depth => TopicSort::Name,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            TopicSort::Name => "sort.name",
            TopicSort::Newest => "sort.newest",
            TopicSort::Oldest => "sort.oldest",
            TopicSort::Depth => "sort.depth",
        }
    }
}

/// The numbers of the topics, by name, and whether the read was incomplete.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TopicStats {
    pub by_name: std::collections::HashMap<String, TopicNumbers>,
    pub partial: bool,
    pub missing: Vec<Missing>,
}

/// The views of an open topic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopicTab {
    Charts,
    Messages,
    /// The partitions of a stream and the lag of each consumer group.
    Partitions,
}

/// A message this session received (TUI-MSG-04): the API does not list a queue, so these rows are what was read.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Received {
    pub id: String,
    pub group: Option<String>,
    pub deliveries: u64,
    pub size: usize,
    pub content_type: String,
    /// The body as text (lossy for bytes that are not UTF-8).
    pub body: String,
    /// The first bytes of the body as they came, which is what the open message shows.
    pub raw: Vec<u8>,
    pub receipt: String,
    /// When it was received (ms since the app opened).
    pub at: u64,
    /// When it turns visible again (ms since the app opened), while it is held.
    pub held_until: Option<u64>,
    /// Acknowledged: it is gone from the queue.
    pub acked: bool,
    /// A record of a stream: its partition and offset (a stream keeps it, there is no hold).
    pub position: Option<(u32, u64)>,
    /// The headers of a record of a stream (a `null` value is `None`).
    pub headers: Vec<(String, Option<String>)>,
    /// A record of a stream: when it was published (ms since the epoch), the time its row shows (D344).
    pub published: Option<i64>,
}

/// The most received messages kept.
pub const MAX_RECEIVED: usize = 1000;

/// How the body of an open message is shown: as sent (the default), formatted, or as base64.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BodyView {
    #[default]
    Sent,
    Formatted,
    Base64,
}

/// The reading of the body of an open message: the first row on the screen, and the search (`/`) with the match the
/// person is on.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reading {
    pub scroll: usize,
    pub find: String,
    pub typing: bool,
    pub hit: usize,
}

/// What the Messages view of a topic holds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Messages {
    /// Newest first.
    pub rows: Vec<Received>,
    pub selected: usize,
    /// How the body of an open message is shown.
    pub view: BodyView,
    /// Where the reading of the open message is, and the text looked for in it.
    pub reading: Reading,
    /// What the last publish, receive or prune said (severity, text).
    pub last: Option<(Severity, String)>,
    /// A stream: the partition last read and where its next read starts, which the read form offers next.
    pub next_read: Option<(u32, u64)>,
    /// A stream: the page being read in the background: the id of the call, which end of the rows it grows and how
    /// many records it asked for.
    pub page: Option<(u64, Toward, u32)>,
    /// A stream: the view follows the end of the partition, and each reading of the partitions brings what was
    /// appended on top.
    pub live: bool,
    /// A stream: following the end was asked for (`Space`). Until then the rows are those of the moment it was read,
    /// so nothing moves under who scrolls.
    pub follow: bool,
    /// A stream opened before the end of its partition is known: the next reading of the partitions starts it.
    pub waiting: bool,
    /// A stream: put the cursor on the last row (the oldest) when the page that is coming arrives (`End`).
    pub select_last: bool,
    /// A stream: the consumer group shown as a reference (`c`, D345): where it is committed in each partition and how
    /// far behind it is. Nothing is read as that group.
    pub group: Option<String>,
    /// What `f` looks for in the rows (D346), and whether the search goes on in the older page that is coming.
    pub find: Option<Find>,
}

/// A search in the rows of the Messages view (D346). In a stream it is a filter: the rows are only the records that
/// have the text, and the older ones are read until the view is filled.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Find {
    pub text: String,
    /// A stream: an older page was asked for this filter; it goes on when the page comes.
    pub pending: bool,
    /// A stream: the records read in the current round; a round stops at [`MAX_RECEIVED`] until `n` or `↓` at the
    /// end of the rows asks for more.
    pub scanned: usize,
    /// A stream: every record read for this filter, the ones without the text included.
    pub read: usize,
    /// A stream: the oldest offset read for this filter, where the next older page ends.
    pub oldest: Option<u64>,
}

/// Which end of the rows of a partition a page grows: the newer records on top, or the older ones below.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toward {
    Older,
    Newer,
    /// A new start (another partition, `Space`, `Home` or `End`): the page replaces the rows.
    Start,
}

/// The charts of one queue (TUI-MSG-11, TUI-MON-*): what was sampled since they were opened.
#[derive(Debug, Clone, PartialEq)]
pub struct TopicMonitor {
    pub name: String,
    pub tab: TopicTab,
    /// Only a queue has the queue's numbers, charts and deliveries: a distributor keeps nothing and a stream is
    /// read by partition and offset.
    pub kind: TopicKind,
    pub dead_letter: bool,
    pub messages: Messages,
    /// The window, the freeze and the scale, as in the charts of a node.
    pub monitor: Monitor,
    /// The reading on a schedule; its data is unused, the samples go to `series`.
    pub feed: Feed<()>,
    /// One ring per line: `visible`, `invisible`, `published`, `consumed`, `acked`, `oldest` and `g:<group>` of a
    /// queue; `lag`, `g:<group>` (its lag), `appended`, `r:<group>` (what it processed) and
    /// `p:<partition>` (its end) of a stream.
    pub series: std::collections::HashMap<String, crate::tui::history::Ring>,
    /// The groups charted, in the order they first showed up (at most three), so their colors stay.
    pub groups: Vec<String>,
    /// The last reading of the partitions of a stream (`None` until the first one arrives).
    pub partitions: Option<Vec<taba_client::stream::PartitionInfo>>,
    /// The partition under the cursor in the Partitions view.
    pub partition: usize,
    /// What the last reading of a stream said, so the next one gives the flow per second.
    pub last_offsets: Option<StreamOffsets>,
}

/// The offsets of a reading of the partitions of a stream; one that did not answer is left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamOffsets {
    pub at: u64,
    /// The end of each partition.
    pub ends: std::collections::HashMap<u32, u64>,
    /// What each group committed in each partition.
    pub committed: std::collections::HashMap<(String, u32), u64>,
}

impl TopicMonitor {
    /// A monitor with nothing sampled yet.
    pub fn new(name: String, tab: TopicTab, kind: TopicKind, dead_letter: bool) -> TopicMonitor {
        TopicMonitor {
            name,
            tab,
            kind,
            dead_letter,
            messages: Messages::default(),
            monitor: Monitor::default(),
            feed: Feed::default(),
            series: std::collections::HashMap::new(),
            groups: Vec::new(),
            partitions: None,
            partition: 0,
            last_offsets: None,
        }
    }

    /// A queue: it has the queue's numbers and charts and can be received from.
    pub fn has_queue(&self) -> bool {
        self.kind == TopicKind::Queue
    }
}

/// The Topics tab (doc 34, section 6.4).
#[derive(Debug, Clone, PartialEq)]
pub struct TopicsScreen {
    /// The strip of charts under the list: what was sampled of the topics that were selected lately (the most
    /// recent last), so going back to one does not start its charts over.
    pub previews: Vec<TopicMonitor>,
    /// Show the dead-letter queues too; off by default (they follow their source queue).
    pub show_dead: bool,
    /// The charts of the queue being looked at (`Enter`), or none while the list is shown.
    pub monitor: Option<TopicMonitor>,
    /// Every topic the server lists, read page by page.
    pub list: Feed<Vec<Topic>>,
    pub reading: Vec<Topic>,
    pub pages: u32,
    /// Their numbers (depth, rates, age, condition), read the same way; a failure leaves the table without them.
    pub stats: Feed<TopicStats>,
    pub stats_reading: TopicStats,
    pub stats_pages: u32,
    /// The selected topic, by name.
    pub selected: Option<String>,
    pub sort: TopicSort,
}

impl Default for TopicsScreen {
    fn default() -> TopicsScreen {
        TopicsScreen {
            show_dead: false,
            previews: Vec::new(),
            monitor: None,
            list: Feed::default(),
            reading: Vec::new(),
            pages: 0,
            stats: Feed::default(),
            stats_reading: TopicStats::default(),
            stats_pages: 0,
            selected: None,
            sort: TopicSort::Name,
        }
    }
}

/// The gateways of one node, and the last answer to `GET /nodes/{nodeId}/gateways` of that node.
#[derive(Debug, Clone, PartialEq)]
pub struct GatewayRead {
    pub node: String,
    pub feed: Feed<GatewayStatus>,
}

/// The charts of the gateways of one node (`g`): the connections, the flow and the errors of every protocol.
#[derive(Debug, Clone, PartialEq)]
pub struct GatewayCharts {
    /// The node being charted.
    pub node: String,
    /// The window, the freeze and the scale, as in the charts of the cluster.
    pub monitor: Monitor,
}

/// The Gateways tab (doc 34, section 6.8): the gateway of every node, one row per protocol — on or off, the
/// port, the connections, the requests and the errors. A gateway that is off is not a failed read.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GatewaysScreen {
    /// One read per node, kept once the node was seen (it stays after the node leaves the list).
    pub reads: Vec<GatewayRead>,
    /// The selected row of the flat table (a node and a protocol).
    pub selected: usize,
    /// The samples of the charts: one ring per `(node, protocol, line)`, where the line is `connections`, or
    /// `requests` and `errors` (a rate). The `History` of the cluster is keyed by `(node, Series)`, and `Series`
    /// is a fixed enum that cannot tell the protocols apart, so the tab keeps its own rings.
    pub series: HashMap<(String, String, String), Ring>,
    /// The last reading of each `(node, protocol)`, for the two per-second rates.
    counters: HashMap<(String, String), (u64, f64, f64)>,
    /// The instant of the last sample of each node: the reads are one per node, so the interval of the history is
    /// kept per node, and the reply of one node never swallows the sample of another.
    last_sample: HashMap<String, u64>,
    /// The charts of the gateways (`g`), or none while the table is shown.
    pub charts: Option<GatewayCharts>,
}

impl GatewaysScreen {
    /// The read of a node, created on first use.
    pub fn read(&mut self, node: &str) -> &mut Feed<GatewayStatus> {
        if let Some(at) = self.reads.iter().position(|r| r.node == node) {
            return &mut self.reads[at].feed;
        }
        self.reads.push(GatewayRead {
            node: node.to_owned(),
            feed: Feed::default(),
        });
        self.reads
            .last_mut()
            .map(|r| &mut r.feed)
            .expect("just pushed")
    }

    /// The last read of a node, if it was ever asked for.
    pub fn status(&self, node: &str) -> Option<&Feed<GatewayStatus>> {
        self.reads.iter().find(|r| r.node == node).map(|r| &r.feed)
    }

    /// Forgets every read (the list of nodes is read again from scratch).
    pub fn reset(&mut self) {
        self.reads.clear();
        self.selected = 0;
        self.series.clear();
        self.counters.clear();
        self.last_sample.clear();
        self.charts = None;
    }

    /// Samples the reads of the tab, at most once per interval and per node: the connections open, and the
    /// requests and the errors per second, from two consecutive reads. A read that did not come back leaves a gap.
    pub fn sample(&mut self, now: u64, interval_ms: u64, cap: usize) {
        let mut sampled: Vec<((String, String, String), Point)> = Vec::new();
        for read in &self.reads {
            let due = !self
                .last_sample
                .get(&read.node)
                .is_some_and(|t| now < t + interval_ms);
            if !due {
                continue;
            }
            self.last_sample.insert(read.node.clone(), now);
            sample_read(read, &mut self.counters, now, &mut sampled);
        }
        for (key, point) in sampled {
            self.series
                .entry(key)
                .or_insert_with(|| Ring::new(cap))
                .push(point);
        }
    }
}

/// One reading of one node: the connections open, and the requests and the errors per second. A counter that went
/// down is a node that restarted — no sample, never a negative rate. A read that failed after answering keeps its
/// last numbers, marked as an incomplete sample.
fn sample_read(
    read: &GatewayRead,
    counters: &mut HashMap<(String, String), (u64, f64, f64)>,
    now: u64,
    out: &mut Vec<((String, String, String), Point)>,
) {
    let Some(status) = read.feed.data.as_ref() else {
        return;
    };
    let partial = read.feed.error.is_some();
    for gateway in &status.gateways {
        let at = |value: f64| Point {
            at: now,
            value,
            partial,
        };
        let key = |line: &str| (read.node.clone(), gateway.protocol.clone(), line.to_owned());
        out.push((key("connections"), at(gateway.connections.max(0) as f64)));
        let previous = counters.insert(
            (read.node.clone(), gateway.protocol.clone()),
            (now, gateway.requests as f64, gateway.errors as f64),
        );
        let Some((then, requests, errors)) = previous else {
            continue;
        };
        let seconds = now.saturating_sub(then) as f64 / 1000.0;
        if let Some(rate) = prom::rate(requests, gateway.requests as f64, seconds) {
            out.push((key("requests"), at(rate)));
        }
        if let Some(rate) = prom::rate(errors, gateway.errors as f64, seconds) {
            out.push((key("errors"), at(rate)));
        }
    }
}

/// The Profiles tab (doc 34, section 6.7): the profiles file and the selected profile.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfilesScreen {
    pub file: ConfigFile,
    pub selected: Option<String>,
}

pub struct Model {
    pub lang: Lang,
    pub theme: Theme,
    pub profile: String,
    pub url: String,
    pub tab: Tab,
    pub size: (u16, u16),
    /// Milliseconds since the app opened, from the last tick.
    pub now: u64,
    /// The wall clock at the last tick (ms since the epoch, UTC).
    pub wall_ms: i64,
    pub paused: bool,
    /// `false` while the terminal does not have the focus.
    pub focused: bool,
    pub quit: bool,
    pub modal: Option<Modal>,
    /// What the list of each tab is filtered by (`/`).
    pub filters: Filters,
    pub notice: Option<Notice>,
    /// An action that is running (its reply has not come).
    pub busy: Option<ApiCall>,
    pub me: Feed<Me>,
    pub status: Feed<ClusterStatus>,
    /// `GET /cluster/status` answered `401`/`403` for this token: the screen falls back to `GET /nodes`.
    pub status_denied: Option<Fail>,
    pub cluster: ClusterScreen,
    pub tokens: TokensScreen,
    pub topics: TopicsScreen,
    pub gateways: GatewaysScreen,
    pub transactions: TransactionsScreen,
    /// Makes the `id` of a transaction from the wall clock (the tests give predictable ones).
    pub new_id: fn(i64) -> String,
    pub profiles: ProfilesScreen,
    /// Waiting for the person to choose a profile: nothing is read until then.
    pub awaiting_profile: bool,
    pub history: History,
    pub next_id: u64,
    /// Bumped when the screens are reset; a reply of an older generation is dropped.
    pub generation: u64,
}

impl Model {
    pub fn new(options: Options) -> Model {
        // With one profile (or none) there is nothing to choose.
        let choose = options.choose_profile && options.profiles.profiles.len() > 1;
        // With none, the form for the first one opens at once.
        let create = options.choose_profile && options.profiles.profiles.is_empty();
        let first = choose.then(|| {
            let file = &options.profiles;
            let selected = file
                .default
                .as_ref()
                .and_then(|name| file.profiles.iter().position(|(n, _)| n == name))
                .unwrap_or(0);
            Modal::Profiles { selected }
        });
        let mut model = Model {
            lang: options.lang,
            theme: options.theme,
            profile: options.profile,
            url: options.url,
            tab: Tab::Cluster,
            size: (80, 24),
            now: 0,
            wall_ms: 0,
            paused: false,
            focused: true,
            quit: false,
            modal: first,
            filters: Filters::default(),
            notice: None,
            busy: None,
            me: Feed::default(),
            status: Feed::default(),
            status_denied: None,
            cluster: ClusterScreen::default(),
            tokens: TokensScreen::default(),
            topics: TopicsScreen::default(),
            gateways: GatewaysScreen::default(),
            transactions: TransactionsScreen::default(),
            new_id: transactions::random_id,
            profiles: ProfilesScreen {
                selected: options.profiles.default.clone(),
                file: options.profiles,
            },
            awaiting_profile: choose || create,
            history: History::new(options.retention_secs, options.interval_secs),
            next_id: 1,
            generation: 0,
        };
        if create {
            crate::tui::screens::profiles::open_form(&mut model, None);
        }
        model
    }

    /// Starts over with another profile: what was read from the old server is dropped, and so is any reply still
    /// on its way (its generation is old).
    pub fn reconnect(&mut self, profile: String, url: String) {
        self.profile = profile;
        self.url = url;
        self.generation += 1;
        self.awaiting_profile = false;
        self.busy = None;
        self.filters = Filters::default();
        self.me = Feed::default();
        self.status = Feed::default();
        self.status_denied = None;
        self.cluster = ClusterScreen::default();
        self.tokens = TokensScreen::default();
        self.topics = TopicsScreen::default();
        self.gateways = GatewaysScreen::default();
        self.transactions = TransactionsScreen::default();
        let retention = self.history.retention_ms() / 1000;
        let interval = self.history.interval_ms() / 1000;
        self.history = History::new(retention, interval);
    }

    pub fn id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn tx(&self) -> Tx {
        Tx(self.lang)
    }

    /// `true` when this token may read the cluster's detail and manage the tokens (root, no authentication, or the
    /// `admin` permission).
    pub fn is_admin(&self) -> bool {
        self.me.data.as_ref().is_some_and(Me::is_admin)
    }

    /// `true` for the root token (or no authentication): stopping the cluster and the `admin` tokens are its alone.
    pub fn is_root(&self) -> bool {
        self.me.data.as_ref().is_some_and(Me::is_root)
    }

    /// The cluster-wide status is read with this token.
    pub fn uses_status(&self) -> bool {
        self.is_admin() && self.status_denied.is_none()
    }

    /// Any feed that ended in a connection failure: the server cannot be reached.
    pub fn is_offline(&self) -> bool {
        let feeds = [
            self.me.error.as_ref(),
            self.status.error.as_ref(),
            self.cluster.nodes.error.as_ref(),
        ];
        feeds.into_iter().flatten().any(Fail::is_offline)
    }

    /// The worst condition for the status line: its severity and the word (a condition name, or a state key).
    pub fn health(&self) -> (Severity, String) {
        if self.is_offline() {
            return (Severity::Critical, "offline".to_owned());
        }
        if let Some(status) = &self.status.data {
            let severity = status
                .conditions
                .iter()
                .map(|c| c.severity)
                .max()
                .unwrap_or(Severity::Ok);
            let word = if status.worst.is_empty() {
                "ok"
            } else {
                &status.worst
            };
            return (severity, word.to_owned());
        }
        if let Some(nodes) = &self.cluster.nodes.data {
            let bad = nodes
                .items
                .iter()
                .any(|n| !n.reachable || !matches!(n.state.as_str(), "active" | ""));
            if bad || nodes.partial {
                return (Severity::Warning, "degraded".to_owned());
            }
            return (Severity::Ok, "ok".to_owned());
        }
        (Severity::Ok, "unknown".to_owned())
    }

    pub fn notify(&mut self, severity: Severity, text: String) {
        self.notice = Some(Notice {
            severity,
            text,
            until: self.now + 5000,
        });
    }
}

/// The catalog in a language: the views and the update ask it for their texts.
#[derive(Debug, Clone, Copy)]
pub struct Tx(pub Lang);

impl Tx {
    pub fn t(self, key: &str) -> String {
        i18n::tr(self.0, key)
    }

    pub fn tw(self, key: &str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
        i18n::tr_with(self.0, key, args)
    }

    pub fn tn(self, key: &str, n: u64) -> String {
        i18n::tr_n(self.0, key, n)
    }
}

#[cfg(test)]
mod tests;

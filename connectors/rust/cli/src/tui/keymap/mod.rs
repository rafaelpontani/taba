//! The one table of keys (doc 34, section 5): action ⇄ keys. The program reads its keys from here, and the help
//! (`?`), the footer and the command palette (`:`) are generated from the same table, so they never disagree.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// Where a binding applies. A screen's scope is looked up before `Global`, so it may shadow a global key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Global,
    Cluster,
    Monitor,
    Tokens,
    Topics,
    /// The Messages view of an open topic.
    Messages,
    Profiles,
    /// The Gateways tab.
    Gateways,
    /// The Transactions tab.
    Transactions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Quit,
    GoTab(u8),
    TabNext,
    TabPrev,
    PaneNext,
    PanePrev,
    Up,
    Down,
    PageUp,
    PageDown,
    First,
    Last,
    Left,
    Right,
    Enter,
    Esc,
    Filter,
    Sort,
    SortReverse,
    Refresh,
    Pause,
    Palette,
    Language,
    Help,
    Submit,
    Detail,
    Drain,
    Return,
    FlushNode,
    FlushAll,
    StopCluster,
    Monitor,
    WindowWider,
    WindowNarrower,
    PauseChart,
    ChartFull,
    Scale,
    Export,
    SwitchProfile,
    TokenNew,
    TokenEdit,
    TokenClone,
    TokenRevoke,
    TopicNew,
    TopicEdit,
    TopicDelete,
    TopicDead,
    TopicSummary,
    TopicCharts,
    TopicMessages,
    /// The partitions of a stream and the lag of its consumer groups.
    TopicPartitions,
    MsgPublish,
    MsgReceive,
    MsgAck,
    MsgAckAll,
    MsgRelease,
    /// The message goes to the dead-letter: only a transaction does it.
    MsgDeadLetter,
    MsgVisibility,
    MsgPrune,
    /// A stream: follow its newest records as they come, or pause.
    MsgLive,
    /// A stream: go to an offset of a partition (a form), and browse from there.
    MsgSeek,
    /// Looks for a text in the rows (key, headers, body, id), and in the older records of a stream.
    MsgFind,
    /// The next row with the text looked for.
    MsgFindNext,
    /// A stream: the consumer group shown as a reference (where it is committed and its lag), one after the other.
    MsgGroup,
    /// A stream: moves a consumer group (a form, then the group's name typed).
    MsgReset,
    /// The numbers of one protocol of one node, on the Gateways tab.
    GatewayDetail,
    /// The charts of the gateways of one node, on the Gateways tab.
    GatewayCharts,
    /// Begins a transaction, or opens the one being put together, on any tab.
    Transaction,
    /// Opens a transaction by its `id`, on the Transactions tab.
    TransactionFind,
    TransactionLive,
    ProfileUse,
    ProfileNew,
    ProfileEdit,
    ProfileDefault,
    ProfileRemove,
    ProfileTest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Code(KeyCode),
    Ctrl(char),
    Alt(KeyCode),
}

/// Ctrl on its own. Windows reports AltGr (how `/`, `?` and `@` are typed on many layouts, ABNT2 among them) as Ctrl+Alt
/// together: that is a typed character, never a Ctrl shortcut.
pub fn ctrl_of(event: &KeyEvent) -> bool {
    event.modifiers.contains(KeyModifiers::CONTROL) && !event.modifiers.contains(KeyModifiers::ALT)
}

/// Alt on its own (see [`ctrl_of`]).
pub fn alt_of(event: &KeyEvent) -> bool {
    event.modifiers.contains(KeyModifiers::ALT) && !event.modifiers.contains(KeyModifiers::CONTROL)
}

impl Key {
    fn matches(self, event: &KeyEvent) -> bool {
        let ctrl = ctrl_of(event);
        let alt = alt_of(event);
        match self {
            Key::Char(c) => matches!(event.code, KeyCode::Char(e) if e == c) && !ctrl && !alt,
            Key::Code(code) => event.code == code && !ctrl && !alt,
            Key::Ctrl(c) => {
                ctrl && matches!(event.code, KeyCode::Char(e) if e.eq_ignore_ascii_case(&c))
            }
            Key::Alt(code) => alt && event.code == code,
        }
    }
}

pub struct Binding {
    pub action: Action,
    pub keys: &'static [Key],
    pub scope: Scope,
    /// The keys as the help shows them (the same in every language).
    pub label: &'static str,
    /// The catalog key of the action's description; `None` keeps the binding out of the help and the palette.
    pub help: Option<&'static str>,
}

const fn bind(
    action: Action,
    scope: Scope,
    keys: &'static [Key],
    label: &'static str,
    help: Option<&'static str>,
) -> Binding {
    Binding {
        action,
        keys,
        scope,
        label,
        help,
    }
}

use Key::{Alt, Char, Code, Ctrl};
use Scope::{Cluster, Gateways, Global, Messages, Monitor, Profiles, Tokens, Topics, Transactions};

pub const BINDINGS: &[Binding] = &[
    bind(
        Action::GoTab(0),
        Global,
        &[Char('1')],
        "1…6",
        Some("keys.tab"),
    ),
    bind(Action::GoTab(1), Global, &[Char('2')], "2", None),
    bind(Action::GoTab(2), Global, &[Char('3')], "3", None),
    bind(Action::GoTab(3), Global, &[Char('4')], "4", None),
    bind(Action::GoTab(4), Global, &[Char('5')], "5", None),
    bind(Action::GoTab(5), Global, &[Char('6')], "6", None),
    bind(
        Action::Transaction,
        Global,
        &[Char('T')],
        "T",
        Some("keys.transaction"),
    ),
    bind(
        Action::TabNext,
        Global,
        &[Char(']'), Alt(KeyCode::Right)],
        "] · Alt+→",
        Some("keys.tab-next"),
    ),
    bind(
        Action::TabPrev,
        Global,
        &[Char('['), Alt(KeyCode::Left)],
        "[ · Alt+←",
        Some("keys.tab-prev"),
    ),
    bind(
        Action::PaneNext,
        Global,
        &[Code(KeyCode::Tab)],
        "Tab",
        Some("keys.pane-next"),
    ),
    bind(
        Action::PanePrev,
        Global,
        &[Code(KeyCode::BackTab)],
        "Shift+Tab",
        Some("keys.pane-prev"),
    ),
    bind(
        Action::Up,
        Global,
        &[Code(KeyCode::Up), Char('k')],
        "↑ k",
        Some("keys.up"),
    ),
    bind(
        Action::Down,
        Global,
        &[Code(KeyCode::Down), Char('j')],
        "↓ j",
        Some("keys.down"),
    ),
    bind(
        Action::PageUp,
        Global,
        &[Code(KeyCode::PageUp), Ctrl('u')],
        "PgUp Ctrl+u",
        Some("keys.page-up"),
    ),
    bind(
        Action::PageDown,
        Global,
        &[Code(KeyCode::PageDown), Ctrl('d')],
        "PgDn Ctrl+d",
        Some("keys.page-down"),
    ),
    bind(
        Action::First,
        Global,
        &[Code(KeyCode::Home), Char('g')],
        "Home g",
        Some("keys.first"),
    ),
    bind(
        Action::Last,
        Global,
        &[Code(KeyCode::End), Char('G')],
        "End G",
        Some("keys.last"),
    ),
    bind(
        Action::Left,
        Global,
        &[Code(KeyCode::Left)],
        "←",
        Some("keys.left"),
    ),
    bind(
        Action::Right,
        Global,
        &[Code(KeyCode::Right)],
        "→",
        Some("keys.right"),
    ),
    bind(
        Action::Enter,
        Global,
        &[Code(KeyCode::Enter)],
        "Enter",
        Some("keys.enter"),
    ),
    bind(
        Action::Esc,
        Global,
        &[Code(KeyCode::Esc)],
        "Esc",
        Some("keys.esc"),
    ),
    bind(
        Action::Filter,
        Global,
        &[Char('/')],
        "/",
        Some("keys.filter"),
    ),
    bind(Action::Sort, Global, &[Char('s')], "s", Some("keys.sort")),
    bind(
        Action::SortReverse,
        Global,
        &[Char('S')],
        "S",
        Some("keys.sort-reverse"),
    ),
    bind(
        Action::Refresh,
        Global,
        &[Char('r')],
        "r",
        Some("keys.refresh"),
    ),
    bind(Action::Pause, Global, &[Char('p')], "p", Some("keys.pause")),
    bind(
        Action::Palette,
        Global,
        &[Char(':')],
        ":",
        Some("keys.palette"),
    ),
    bind(
        Action::Language,
        Global,
        &[Char('l')],
        "l",
        Some("keys.language"),
    ),
    bind(
        Action::Help,
        Global,
        &[Char('h'), Char('?'), Code(KeyCode::F(1))],
        "h F1",
        Some("keys.help"),
    ),
    bind(
        Action::SwitchProfile,
        Global,
        &[Char('o')],
        "o",
        Some("keys.profile-switch"),
    ),
    bind(
        Action::Quit,
        Global,
        &[Char('q'), Ctrl('c')],
        "q Ctrl+c",
        Some("keys.quit"),
    ),
    bind(
        Action::Submit,
        Global,
        &[Ctrl('s')],
        "Ctrl+s",
        Some("keys.submit"),
    ),
    bind(
        Action::Detail,
        Cluster,
        &[Char('i')],
        "i",
        Some("keys.cluster.detail"),
    ),
    bind(
        Action::Drain,
        Cluster,
        &[Char('d')],
        "d",
        Some("keys.cluster.drain"),
    ),
    bind(
        Action::Return,
        Cluster,
        &[Char('u')],
        "u",
        Some("keys.cluster.return"),
    ),
    bind(
        Action::FlushNode,
        Cluster,
        &[Char('b')],
        "b",
        Some("keys.cluster.flush-node"),
    ),
    bind(
        Action::FlushAll,
        Cluster,
        &[Char('B')],
        "B",
        Some("keys.cluster.flush-all"),
    ),
    bind(
        Action::StopCluster,
        Cluster,
        &[Char('S')],
        "S",
        Some("keys.cluster.stop"),
    ),
    bind(
        Action::Monitor,
        Cluster,
        &[Char('m')],
        "m",
        Some("keys.cluster.monitor"),
    ),
    bind(
        Action::WindowWider,
        Monitor,
        &[Char('+'), Char('=')],
        "+",
        Some("keys.monitor.wider"),
    ),
    bind(
        Action::WindowNarrower,
        Monitor,
        &[Char('-'), Char('_')],
        "-",
        Some("keys.monitor.narrower"),
    ),
    bind(
        Action::PauseChart,
        Monitor,
        &[Char(' ')],
        "Space",
        Some("keys.monitor.pause"),
    ),
    bind(
        Action::ChartFull,
        Monitor,
        &[Code(KeyCode::Enter)],
        "Enter",
        Some("keys.monitor.full"),
    ),
    bind(
        Action::Scale,
        Monitor,
        &[Char('z')],
        "z",
        Some("keys.monitor.scale"),
    ),
    bind(
        Action::Export,
        Monitor,
        &[Char('e')],
        "e",
        Some("keys.monitor.export"),
    ),
    bind(
        Action::TokenNew,
        Tokens,
        &[Char('n')],
        "n",
        Some("keys.tokens.new"),
    ),
    bind(
        Action::TokenEdit,
        Tokens,
        &[Char('e')],
        "e",
        Some("keys.tokens.edit"),
    ),
    bind(
        Action::TokenClone,
        Tokens,
        &[Char('c')],
        "c",
        Some("keys.tokens.clone"),
    ),
    bind(
        Action::TokenRevoke,
        Tokens,
        &[Code(KeyCode::Delete), Char('x')],
        "Del x",
        Some("keys.tokens.revoke"),
    ),
    bind(
        Action::TopicNew,
        Topics,
        &[Char('n')],
        "n",
        Some("keys.topics.new"),
    ),
    bind(
        Action::TopicEdit,
        Topics,
        &[Char('e')],
        "e",
        Some("keys.topics.edit"),
    ),
    bind(
        Action::TopicDelete,
        Topics,
        &[Code(KeyCode::Delete), Char('d')],
        "Del d",
        Some("keys.topics.delete"),
    ),
    bind(
        Action::TopicDead,
        Topics,
        &[Char('v')],
        "v",
        Some("keys.topics.dead"),
    ),
    bind(
        Action::TopicSummary,
        Topics,
        &[Char('i')],
        "i",
        Some("keys.topics.summary"),
    ),
    bind(
        Action::TopicCharts,
        Topics,
        &[Char('g')],
        "g",
        Some("keys.topics.charts"),
    ),
    bind(
        Action::TopicMessages,
        Topics,
        &[Char('x')],
        "x",
        Some("keys.topics.messages"),
    ),
    bind(
        Action::TopicPartitions,
        Topics,
        &[Char('t')],
        "t",
        Some("keys.topics.partitions"),
    ),
    bind(
        Action::MsgPublish,
        Messages,
        &[Char('p')],
        "p",
        Some("keys.messages.publish"),
    ),
    bind(
        Action::MsgReceive,
        Messages,
        &[Char('r')],
        "r",
        Some("keys.messages.receive"),
    ),
    bind(
        Action::MsgAck,
        Messages,
        &[Char('a')],
        "a",
        Some("keys.messages.ack"),
    ),
    bind(
        Action::MsgAckAll,
        Messages,
        &[Char('A')],
        "A",
        Some("keys.messages.ack-all"),
    ),
    bind(
        Action::MsgRelease,
        Messages,
        &[Char('v')],
        "v",
        Some("keys.messages.release"),
    ),
    bind(
        Action::MsgDeadLetter,
        Messages,
        &[Char('D')],
        "D",
        Some("keys.messages.dead-letter"),
    ),
    bind(
        Action::MsgPrune,
        Messages,
        &[Char('P')],
        "P",
        Some("keys.messages.prune"),
    ),
    bind(
        Action::MsgLive,
        Messages,
        &[Char(' ')],
        "Space",
        Some("keys.messages.live"),
    ),
    // Here `/` filters nothing: in a stream it goes to an offset.
    bind(
        Action::MsgSeek,
        Messages,
        &[Char('/')],
        "/",
        Some("keys.messages.seek"),
    ),
    bind(
        Action::MsgFind,
        Messages,
        &[Char('f')],
        "f",
        Some("keys.messages.find"),
    ),
    bind(
        Action::MsgFindNext,
        Messages,
        &[Char('n')],
        "n",
        Some("keys.messages.find-next"),
    ),
    bind(
        Action::MsgGroup,
        Messages,
        &[Char('c')],
        "c",
        Some("keys.messages.group"),
    ),
    bind(
        Action::MsgReset,
        Messages,
        &[Char('R')],
        "R",
        Some("keys.messages.reset"),
    ),
    bind(
        Action::GatewayDetail,
        Gateways,
        &[Code(KeyCode::Enter)],
        "Enter",
        Some("keys.gateways.detail"),
    ),
    // `g` is `Home` everywhere else; here it opens the charts, as it does on the Topics tab.
    bind(
        Action::GatewayCharts,
        Gateways,
        &[Char('g')],
        "g",
        Some("keys.gateways.charts"),
    ),
    // The list is not filtered: `/` opens one by its `id`.
    bind(
        Action::TransactionFind,
        Transactions,
        &[Char('/')],
        "/",
        Some("keys.transactions.find"),
    ),
    bind(
        Action::TransactionLive,
        Transactions,
        &[Char(' ')],
        "Space",
        Some("keys.transactions.live"),
    ),
    bind(
        Action::ProfileUse,
        Profiles,
        &[Char('c')],
        "c",
        Some("keys.profiles.use"),
    ),
    bind(
        Action::ProfileNew,
        Profiles,
        &[Char('n')],
        "n",
        Some("keys.profiles.new"),
    ),
    bind(
        Action::ProfileEdit,
        Profiles,
        &[Char('e')],
        "e",
        Some("keys.profiles.edit"),
    ),
    bind(
        Action::ProfileDefault,
        Profiles,
        &[Char('d')],
        "d",
        Some("keys.profiles.default"),
    ),
    bind(
        Action::ProfileRemove,
        Profiles,
        &[Code(KeyCode::Delete), Char('x')],
        "Del x",
        Some("keys.profiles.remove"),
    ),
    bind(
        Action::ProfileTest,
        Profiles,
        &[Char('t')],
        "t",
        Some("keys.profiles.test"),
    ),
];

/// The action of a key in a screen: its own scope first, then the global one.
pub fn resolve(scope: Scope, event: &KeyEvent) -> Option<Action> {
    let find = |wanted: Scope| {
        BINDINGS
            .iter()
            .filter(|b| b.scope == wanted)
            .find(|b| b.keys.iter().any(|k| k.matches(event)))
            .map(|b| b.action)
    };
    find(scope).or_else(|| {
        if scope == Scope::Global {
            None
        } else {
            find(Scope::Global)
        }
    })
}

/// What a scope's help lists: the scope's own bindings, then the global ones that are not shadowed.
pub fn help_for(scope: Scope) -> Vec<&'static Binding> {
    let own = BINDINGS
        .iter()
        .filter(|b| b.scope == scope && b.help.is_some());
    let shadowed = |g: &Binding| {
        BINDINGS.iter().any(|b| {
            b.scope == scope
                && b.scope != Scope::Global
                && b.keys.iter().any(|k| g.keys.contains(k))
        })
    };
    let global = BINDINGS.iter().filter(|b| {
        b.scope == Scope::Global && b.help.is_some() && !(scope != Scope::Global && shadowed(b))
    });
    own.chain(global).collect()
}

/// The first binding of an action, for the footer.
pub fn binding_of(action: Action) -> Option<&'static Binding> {
    BINDINGS.iter().find(|b| b.action == action)
}

#[cfg(test)]
mod tests;

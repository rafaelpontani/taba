//! Messages (doc 19b, section 18.11.5).

use std::cell::Cell;

use taba_client::stream::{Acks, GroupOptions, ReadOptions, Record, StartAt, StreamMessage};
use taba_client::{ConsumeOptions, Message, PublishOptions};

use super::{call, emit, number, one_of, pairs};
use crate::app::{CliError, Command, Ctx, EXIT_EMPTY};
use crate::args::{flag, val, Parsed};
use crate::output::{self, Format};

pub fn commands() -> Vec<Command> {
    vec![
        Command {
            path: &["publish"],
            args: "<topic> [body]",
            summary: "Publishes a message; the body comes from the argument, from --file or from --stdin. On a stream,                       --partition, --header k=v and --acks (quorum, leader, none) also apply.",
            min_pos: 1,
            max_pos: 2,
            opts: vec![
                val("file"),
                flag("stdin"),
                val("content-type"),
                flag("json"),
                flag("text"),
                val("group-id"),
                val("deduplication-id"),
                flag("id-only"),
                val("count"),
                val("partition"),
                val("header"),
                val("acks"),
            ],
            run: publish,
        },
        Command {
            path: &["consume"],
            args: "<topic>",
            summary: "Consumes messages (GET); without --ack it prints the whole message, with the receiptToken. On a                       stream: --partition with --offset or --from (a plain read), or --consumer-group with --consumer-id.",
            min_pos: 1,
            max_pos: 1,
            opts: vec![
                val("max"),
                val("visibility"),
                val("wait"),
                flag("auto-create"),
                flag("persistent"),
                val("idle-timeout"),
                flag("fifo"),
                val("tag"),
                flag("ack"),
                flag("exit-empty"),
                val("partition"),
                val("offset"),
                val("from"),
                val("consumer-group"),
                val("consumer-id"),
                val("auto-offset-reset"),
                flag("auto-commit"),
            ],
            run: consume,
        },
        Command {
            path: &["subscribe"],
            args: "<topic>",
            summary: "Consumes in a loop with long polling; --exec runs a command per message and acknowledges if it exits with 0.",
            min_pos: 1,
            max_pos: 1,
            opts: vec![val("max"), val("visibility"), val("wait"), val("exec"), val("limit")],
            run: subscribe,
        },
        Command {
            path: &["ack"],
            args: "<topic> <id>",
            summary: "Acknowledges a message (DELETE); --receipt is the receiptToken of the last delivery.",
            min_pos: 2,
            max_pos: 2,
            opts: vec![val("receipt")],
            run: ack,
        },
        Command {
            path: &["visibility"],
            args: "<topic> <id>",
            summary: "Sets the invisibility of a delivered message (PUT); --seconds 0 returns it right away.",
            min_pos: 2,
            max_pos: 2,
            opts: vec![val("receipt"), val("seconds")],
            run: visibility,
        },
    ]
}

/// Where the body comes from: the argument, `--file` or `--stdin`, and only one of them.
fn read_body(ctx: &mut Ctx<'_>, p: &Parsed) -> Result<Vec<u8>, CliError> {
    let sources = usize::from(p.positional.len() > 1)
        + usize::from(p.has_values("file"))
        + usize::from(p.flag("stdin"));
    if sources != 1 {
        return Err(CliError::usage(if sources == 0 {
            "give the body: as an argument, with --file <file> or with --stdin"
        } else {
            "the body comes from a single place: the argument, --file or --stdin"
        }));
    }
    if let Some(path) = p.value("file") {
        return std::fs::read(path)
            .map_err(|e| CliError::File(format!("could not read {path}: {e}")));
    }
    if p.flag("stdin") {
        let mut body = Vec::new();
        ctx.input
            .read_to_end(&mut body)
            .map_err(|e| CliError::File(format!("could not read standard input: {e}")))?;
        return Ok(body);
    }
    Ok(p.positional[1].clone().into_bytes())
}

fn content_type(p: &Parsed) -> Result<Option<String>, CliError> {
    let chosen = usize::from(p.has_values("content-type"))
        + usize::from(p.flag("json"))
        + usize::from(p.flag("text"));
    if chosen > 1 {
        return Err(CliError::usage(
            "use only one of --content-type, --json and --text",
        ));
    }
    Ok(if p.flag("json") {
        Some("application/json".to_owned())
    } else if p.flag("text") {
        Some("text/plain; charset=utf-8".to_owned())
    } else {
        p.value("content-type").map(str::to_owned)
    })
}

fn publish(ctx: &mut Ctx<'_>, p: &Parsed) -> Result<(), CliError> {
    let topic = p.positional[0].clone();
    let body = read_body(ctx, p)?;
    let count = number(p, "count")?.unwrap_or(1);
    if count == 0 {
        return Err(CliError::usage("--count must be at least 1"));
    }
    let mut options = PublishOptions {
        content_type: content_type(p)?,
        group_id: p.value("group-id").map(str::to_owned),
        deduplication_id: p.value("deduplication-id").map(str::to_owned),
        request_id: ctx.globals.request_id.clone(),
        fifo: false,
    };
    if p.has_values("partition") || p.has_values("header") || p.has_values("acks") {
        if options.deduplication_id.is_some() {
            return Err(CliError::usage(
                "--deduplication-id does not apply to a stream",
            ));
        }
        return publish_record(ctx, p, &topic, body, options, count);
    }
    let client = ctx.api_client()?;
    for _ in 0..count {
        let response = match client.publish(&topic, &body, &options) {
            // Outside FIFO a publication that failed on the hand-off is not retried (it would duplicate); on FIFO the
            // primary deduplicates, so retrying is safe. Only here does the CLI find out which case it is.
            Err(e) if e.status == 502 || e.status == 504 => {
                let is_fifo = client.get_topic(&topic).ok().and_then(|t| t.fifo) == Some(true);
                if !is_fifo {
                    return Err(e.into());
                }
                options.fifo = true;
                client.publish(&topic, &body, &options)?
            }
            other => other?,
        };
        if p.flag("id-only") {
            if let Some(id) = &response.id {
                if !ctx.globals.quiet {
                    ctx.say(id)?;
                }
                continue;
            }
        }
        emit(ctx, &response.raw)?;
    }
    Ok(())
}

/// A record to a stream (`--partition`, `--header`, `--acks`).
fn publish_record(
    ctx: &mut Ctx<'_>,
    p: &Parsed,
    topic: &str,
    body: Vec<u8>,
    options: PublishOptions,
    count: u64,
) -> Result<(), CliError> {
    let acks = match one_of(p, "acks", &["quorum", "leader", "none"])?.as_deref() {
        Some("leader") => Acks::Leader,
        Some("none") => Acks::None,
        _ => Acks::Quorum,
    };
    let mut record = Record::new(body);
    record.content_type = options.content_type;
    record.group_id = options.group_id;
    record.headers = pairs(p, "header")?;
    record.partition = number(p, "partition")?.map(|n| u32::try_from(n).unwrap_or(u32::MAX));
    let client = ctx.api_client()?;
    for _ in 0..count {
        let produced = client.publish_record(topic, &record, acks)?;
        if p.flag("id-only") {
            if let Some(id) = &produced.id {
                if !ctx.globals.quiet {
                    ctx.say(id)?;
                }
                continue;
            }
        }
        emit(ctx, &produced.raw)?;
    }
    Ok(())
}

/// Whether the options of a stream read were given.
fn stream_read(p: &Parsed) -> bool {
    [
        "partition",
        "offset",
        "from",
        "consumer-group",
        "consumer-id",
        "auto-offset-reset",
    ]
    .iter()
    .any(|o| p.has_values(o))
        || p.flag("auto-commit")
}

/// A read of a stream: by partition and offset, or as a member of a consumer group (`--ack` commits).
fn consume_stream(ctx: &mut Ctx<'_>, p: &Parsed) -> Result<(), CliError> {
    if p.has_values("visibility") || p.flag("auto-create") {
        return Err(CliError::usage(
            "--visibility and --auto-create do not apply to a stream",
        ));
    }
    let topic = p.positional[0].clone();
    let max = number(p, "max")?.map(|n| n as u32);
    let wait = number(p, "wait")?.map(|n| n as u32);
    let client = ctx.api_client()?;
    let (messages, raw): (Vec<StreamMessage>, String) = if let Some(group) =
        p.value("consumer-group")
    {
        if p.has_values("partition") || p.has_values("offset") || p.has_values("from") {
            return Err(CliError::usage(
                "--partition, --offset and --from do not combine with --consumer-group",
            ));
        }
        let member = p
            .value("consumer-id")
            .ok_or_else(|| CliError::usage("--consumer-id is required with --consumer-group"))?;
        let page = client.consume_group(
            &topic,
            &GroupOptions {
                consumer_group: group.to_owned(),
                consumer_id: member.to_owned(),
                auto_offset_reset: one_of(p, "auto-offset-reset", &["earliest", "latest"])?,
                auto_commit: p.flag("auto-commit"),
                max_messages: max,
                wait_time: wait,
            },
        )?;
        (page.messages, page.raw)
    } else {
        if p.has_values("consumer-id") || p.has_values("auto-offset-reset") || p.flag("auto-commit")
        {
            return Err(CliError::usage(
                "--consumer-id, --auto-offset-reset and --auto-commit only apply with --consumer-group",
            ));
        }
        if p.flag("ack") {
            return Err(CliError::usage(
                "--ack on a stream commits a consumer group: give --consumer-group",
            ));
        }
        let start = match (number(p, "offset")?, p.value("from")) {
            (Some(_), Some(_)) => {
                return Err(CliError::usage("use only one of --offset and --from"));
            }
            (Some(o), None) => Some(StartAt::Offset(o)),
            (None, Some("earliest")) => Some(StartAt::Earliest),
            (None, Some("latest")) => Some(StartAt::Latest),
            (None, Some(instant)) => Some(StartAt::Time(instant.to_owned())),
            (None, None) => None,
        };
        let page = client.read_partition(
            &topic,
            &ReadOptions {
                partition: number(p, "partition")?.map(|n| u32::try_from(n).unwrap_or(u32::MAX)),
                start,
                max_messages: max,
                wait_time: wait,
            },
        )?;
        (page.messages, page.raw)
    };
    if !ctx.globals.quiet {
        match ctx.format()? {
            Format::Raw => {
                for m in &messages {
                    ctx.say(String::from_utf8_lossy(&m.body).trim_end_matches(['\r', '\n']))?;
                }
            }
            _ => emit(ctx, &raw)?,
        }
    }
    // One commit covers the records before it in the same partition: the last of each partition is enough.
    if p.flag("ack") {
        let mut last: std::collections::BTreeMap<u32, &StreamMessage> =
            std::collections::BTreeMap::new();
        for m in &messages {
            last.insert(m.partition, m);
        }
        for m in last.values() {
            client.commit(&topic, m)?;
        }
    }
    if p.flag("exit-empty") && messages.is_empty() {
        return Err(CliError::Exit(EXIT_EMPTY));
    }
    Ok(())
}

fn consume(ctx: &mut Ctx<'_>, p: &Parsed) -> Result<(), CliError> {
    if stream_read(p) {
        return consume_stream(ctx, p);
    }
    let auto_create = p.flag("auto-create");
    if !auto_create
        && (p.flag("persistent")
            || p.flag("fifo")
            || p.has_values("idle-timeout")
            || p.has_values("tag"))
    {
        return Err(CliError::usage(
            "--persistent, --fifo, --idle-timeout and --tag only apply with --auto-create",
        ));
    }
    let options = ConsumeOptions {
        max_messages: number(p, "max")?.map(|n| n as u32),
        visibility_timeout: number(p, "visibility")?.map(|n| n as u32),
        wait_time: number(p, "wait")?.map(|n| n as u32),
        auto_create,
        volatile: p.flag("persistent").then_some(false),
        idle_timeout: number(p, "idle-timeout")?.map(|n| n as u32),
        fifo: p.flag("fifo").then_some(true),
        tags: pairs(p, "tag")?,
        request_id: ctx.globals.request_id.clone(),
    };
    let client = ctx.api_client()?;
    let messages = client.consume(&p.positional[0], &options)?;
    let format = ctx.format()?;
    if !ctx.globals.quiet {
        match format {
            Format::Raw => {
                for m in &messages {
                    ctx.say(String::from_utf8_lossy(&m.body).trim_end_matches(['\r', '\n']))?;
                }
            }
            _ => {
                let raws: Vec<&str> = messages.iter().map(|m| m.raw.as_str()).collect();
                emit(ctx, &format!("{{\"messages\":[{}]}}", raws.join(",")))?;
            }
        }
    }
    if p.flag("ack") {
        for m in &messages {
            send_ack(ctx, &client, &p.positional[0], &m.id, &m.receipt_token)?;
        }
    }
    if p.flag("exit-empty") && messages.is_empty() {
        return Err(CliError::Exit(EXIT_EMPTY));
    }
    Ok(())
}

fn print_message(ctx: &mut Ctx<'_>, m: &Message) -> Result<(), CliError> {
    if ctx.globals.quiet {
        return Ok(());
    }
    match ctx.format()? {
        Format::Raw => ctx.say(String::from_utf8_lossy(&m.body).trim_end_matches(['\r', '\n'])),
        format => {
            let text = output::render(&m.raw, format);
            ctx.say(&text)
        }
    }
}

fn subscribe(ctx: &mut Ctx<'_>, p: &Parsed) -> Result<(), CliError> {
    let options = ConsumeOptions {
        max_messages: Some(number(p, "max")?.unwrap_or(1) as u32),
        visibility_timeout: number(p, "visibility")?.map(|n| n as u32),
        wait_time: Some(number(p, "wait")?.unwrap_or(20) as u32),
        request_id: ctx.globals.request_id.clone(),
        ..ConsumeOptions::default()
    };
    let limit = number(p, "limit")?;
    let exec = p.value("exec").map(str::to_owned);
    let client = ctx.api_client()?;
    let handled = Cell::new(0u64);
    let stop = || limit.is_some_and(|n| handled.get() >= n);
    let mut fatal: Option<CliError> = None;
    let result = client.subscribe(&p.positional[0], &options, stop, |m| {
        handled.set(handled.get() + 1);
        match &exec {
            Some(command) => match ctx.platform.exec(command, &m.body) {
                Ok(0) => Ok(()),
                Ok(code) => Err(format!(
                    "the command exited with {code}; message {} was not acknowledged",
                    m.id
                )
                .into()),
                Err(e) => Err(format!("could not run `{command}`: {e}").into()),
            },
            None => print_message(ctx, m).map_err(|e| {
                fatal = Some(e);
                "failed to print".into()
            }),
        }
    });
    if let Some(error) = fatal {
        return Err(error);
    }
    result?;
    Ok(())
}

fn receipt(p: &Parsed) -> Result<&str, CliError> {
    p.value("receipt").ok_or_else(|| {
        CliError::usage("--receipt is required: the receiptToken of the last delivery")
    })
}

fn message_path(topic: &str, id: &str) -> String {
    format!(
        "/topics/{}/messages/{}",
        taba_client::http::percent_encode(topic),
        taba_client::http::percent_encode(id)
    )
}

/// `DELETE /topics/{topic}/messages/{id}?receiptToken=`, with the `--request-id`.
fn send_ack(
    ctx: &Ctx<'_>,
    client: &taba_client::Client,
    topic: &str,
    id: &str,
    token: &str,
) -> Result<(), CliError> {
    client.call(&call(ctx, "DELETE", message_path(topic, id)).query("receiptToken", token))?;
    Ok(())
}

fn ack(ctx: &mut Ctx<'_>, p: &Parsed) -> Result<(), CliError> {
    let token = receipt(p)?.to_owned();
    let client = ctx.api_client()?;
    send_ack(ctx, &client, &p.positional[0], &p.positional[1], &token)
}

fn visibility(ctx: &mut Ctx<'_>, p: &Parsed) -> Result<(), CliError> {
    let token = receipt(p)?.to_owned();
    let seconds = number(p, "seconds")?.ok_or_else(|| {
        CliError::usage("--seconds is required (0 returns the message right away)")
    })?;
    let client = ctx.api_client()?;
    let c = call(
        ctx,
        "PUT",
        format!(
            "{}/visibility",
            message_path(&p.positional[0], &p.positional[1])
        ),
    )
    .query("receiptToken", &token)
    .json_body(format!("{{\"visibilityTimeout\":{seconds}}}"));
    emit(ctx, &client.call(&c)?.text())
}

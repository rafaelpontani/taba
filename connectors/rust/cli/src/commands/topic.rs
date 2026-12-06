//! Topics (doc 19b, section 18.11.4).

use taba_client::stream::StreamRequest;
use taba_client::{Nullable, TopicRequest, TopicUpdate};

use super::{call, emit, number, one_of, paged, pairs};
use crate::app::{CliError, Command, Ctx};
use crate::args::{flag, val, Parsed};

pub fn commands() -> Vec<Command> {
    vec![
        Command {
            path: &["topic", "create"],
            args: "<name>",
            summary: "Creates a topic (POST /topics). --type is required (queue, distributor or stream; a stream takes                       --partitions and --max-bytes). --or-update declares it (PUT):                       creates or brings it to the options given, the others back to the default.",
            min_pos: 1,
            max_pos: 1,
            opts: vec![
                val("type"),
                val("tag"),
                val("prefix"),
                flag("volatile"),
                val("idle-timeout"),
                flag("fifo"),
                val("max-message-bytes"),
                val("ttl"),
                val("max-deliveries"),
                val("partitions"),
                val("max-bytes"),
                flag("or-update"),
                val("recreate"),
                flag("yes"),
            ],
            run: create,
        },
        Command {
            path: &["topic", "list"],
            args: "",
            summary: "Lists the topics (GET /topics); --all walks through all the pages.",
            min_pos: 0,
            max_pos: 0,
            opts: vec![
                val("name"),
                val("sort"),
                val("limit"),
                val("cursor"),
                flag("all"),
            ],
            run: list,
        },
        Command {
            path: &["topic", "get"],
            args: "<name>",
            summary: "Shows a topic (GET /topics/{topic}).",
            min_pos: 1,
            max_pos: 1,
            opts: vec![],
            run: get,
        },
        Command {
            path: &["topic", "update"],
            args: "<name>",
            summary: "Changes a topic (PATCH); only what was given is sent.",
            min_pos: 1,
            max_pos: 1,
            opts: vec![
                val("tag"),
                flag("clear-tags"),
                val("prefix"),
                flag("clear-prefixes"),
                val("idle-timeout"),
                val("max-message-bytes"),
                val("ttl"),
                val("max-deliveries"),
                val("partitions"),
                val("max-bytes"),
            ],
            run: update,
        },
        Command {
            path: &["topic", "delete"],
            args: "<name>",
            summary: "Removes a topic and all its messages (asks for confirmation; --yes skips it).                       --if-empty only removes a queue with no message.",
            min_pos: 1,
            max_pos: 1,
            opts: vec![flag("yes"), flag("if-empty")],
            run: delete,
        },
        Command {
            path: &["topic", "partitions"],
            args: "<name>",
            summary: "Shows the partitions of a stream (GET /topics/{topic}/partitions): primary, replicas, first and                       end offsets and the lag of each consumer group.",
            min_pos: 1,
            max_pos: 1,
            opts: vec![],
            run: partitions,
        },
        Command {
            path: &["topic", "reset-offsets"],
            args: "<name>",
            summary: "Moves a consumer group of a stream (PUT /topics/{topic}/offsets): --to earliest, latest or an                       RFC 3339 instant, or --offset partition=offset (repeatable); its leases end.",
            min_pos: 1,
            max_pos: 1,
            opts: vec![val("consumer-group"), val("to"), val("offset")],
            run: reset_offsets,
        },
    ]
}

fn partitions(ctx: &mut Ctx<'_>, p: &Parsed) -> Result<(), CliError> {
    let client = ctx.api_client()?;
    let c = call(
        ctx,
        "GET",
        format!(
            "/topics/{}/partitions",
            taba_client::http::percent_encode(&p.positional[0])
        ),
    );
    emit(ctx, &client.call(&c)?.text())
}

fn reset_offsets(ctx: &mut Ctx<'_>, p: &Parsed) -> Result<(), CliError> {
    let group = p
        .value("consumer-group")
        .ok_or_else(|| CliError::usage("--consumer-group is required"))?;
    let target = match (p.value("to"), pairs(p, "offset")?) {
        (Some(to), offsets) if offsets.is_empty() => {
            format!("\"to\":{}", taba_client::json::quote(to))
        }
        (None, offsets) if !offsets.is_empty() => {
            let mut items = Vec::new();
            for (partition, offset) in offsets {
                let (Ok(partition), Ok(offset)) = (partition.parse::<u32>(), offset.parse::<u64>())
                else {
                    return Err(CliError::usage(
                        "--offset must have the form partition=offset (numbers)",
                    ));
                };
                items.push(format!("\"{partition}\":{offset}"));
            }
            format!("\"offsets\":{{{}}}", items.join(","))
        }
        _ => {
            return Err(CliError::usage(
                "give --to (earliest, latest or an instant) or --offset partition=offset, not both",
            ))
        }
    };
    let client = ctx.api_client()?;
    let c = call(
        ctx,
        "PUT",
        format!(
            "/topics/{}/offsets",
            taba_client::http::percent_encode(&p.positional[0])
        ),
    )
    .json_body(format!(
        "{{\"consumerGroup\":{},{target}}}",
        taba_client::json::quote(group)
    ));
    emit(ctx, &client.call(&c)?.text())
}

fn create(ctx: &mut Ctx<'_>, p: &Parsed) -> Result<(), CliError> {
    let topic_type = one_of(p, "type", &["queue", "distributor", "stream"])?
        .ok_or_else(|| CliError::usage("--type is required (queue, distributor or stream)"))?;
    let stream = topic_type == "stream";
    if !stream && (p.has_values("partitions") || p.has_values("max-bytes")) {
        return Err(CliError::usage(
            "--partitions and --max-bytes only apply to a stream",
        ));
    }
    if stream
        && (p.flag("volatile")
            || p.flag("fifo")
            || p.has_values("idle-timeout")
            || p.has_values("max-deliveries")
            || p.has_values("prefix"))
    {
        return Err(CliError::usage(
            "--volatile, --fifo, --idle-timeout, --max-deliveries and --prefix do not apply to a stream",
        ));
    }
    let request = TopicRequest {
        name: p.positional[0].clone(),
        topic_type,
        tags: pairs(p, "tag")?,
        prefixes: p.values("prefix").into_iter().map(str::to_owned).collect(),
        volatile: p.flag("volatile").then_some(true),
        idle_timeout: number(p, "idle-timeout")?,
        fifo: p.flag("fifo").then_some(true),
        max_message_bytes: number(p, "max-message-bytes")?,
        ttl: number(p, "ttl")?,
        max_deliveries: number(p, "max-deliveries")?,
    };
    let (create_body, put_body) = if stream {
        let request = StreamRequest {
            name: request.name.clone(),
            partitions: number(p, "partitions")?.map(|n| u32::try_from(n).unwrap_or(u32::MAX)),
            ttl: request.ttl,
            max_bytes: number(p, "max-bytes")?,
            max_message_bytes: request.max_message_bytes,
            tags: request.tags.clone(),
        };
        (request.to_json(), request.to_put_json())
    } else {
        (request.to_json(), request.to_put_json())
    };
    if p.flag("or-update") {
        return create_or_update(ctx, p, &request.name, put_body);
    }
    if p.value("recreate").is_some() {
        return Err(CliError::usage("--recreate only goes with --or-update"));
    }
    let client = ctx.api_client()?;
    let mut c = call(ctx, "POST", "/topics").json_body(create_body);
    c.recover = vec![(409, "topic.already-exists")];
    let mut reply = client.call(&c)?;
    if reply.recovered {
        reply = client.call(&call(
            ctx,
            "GET",
            format!(
                "/topics/{}",
                taba_client::http::percent_encode(&request.name)
            ),
        ))?;
    }
    emit(ctx, &reply.text())
}

/// `PUT /topics/{topic}`: the topic goes to standard output as in `create`, and the outcome (`created`,
/// `updated` or `recreated`) to the error output, so a pipe still reads only the topic. The `200` does not
/// tell "changed" from "the same": both are `updated`.
fn create_or_update(
    ctx: &mut Ctx<'_>,
    p: &Parsed,
    name: &str,
    body: String,
) -> Result<(), CliError> {
    let recreate = one_of(p, "recreate", &["if-empty", "always"])?;
    if recreate.as_deref() == Some("always") {
        ctx.require_confirmation(
            p.flag("yes"),
            &format!(
                "If an immutable option differs, `{name}` is recreated and all its messages are lost. Go on?"
            ),
        )?;
    }
    let client = ctx.api_client()?;
    let mut c = call(
        ctx,
        "PUT",
        format!("/topics/{}", taba_client::http::percent_encode(name)),
    )
    .json_body(body);
    if let Some(value) = &recreate {
        c = c.query("recreate", value);
    }
    let reply = client.call(&c)?;
    let recreated = reply.headers.iter().any(|(k, v)| {
        k.eq_ignore_ascii_case("taba-topic-recreated") && v.trim().eq_ignore_ascii_case("true")
    });
    let outcome = match reply.status {
        201 if recreated => "recreated",
        201 => "created",
        _ => "updated",
    };
    emit(ctx, &reply.text())?;
    if !ctx.globals.quiet {
        let _ = writeln!(ctx.err, "{outcome}");
    }
    Ok(())
}

fn list(ctx: &mut Ctx<'_>, p: &Parsed) -> Result<(), CliError> {
    let mut query = Vec::new();
    for (opt, key) in [("name", "name"), ("sort", "sort"), ("limit", "limit")] {
        if let Some(v) = p.value(opt) {
            if opt == "limit" {
                number(p, "limit")?;
            }
            query.push((key.to_owned(), v.to_owned()));
        }
    }
    let client = ctx.api_client()?;
    let text = paged(
        ctx,
        &client,
        "/topics",
        query,
        p.flag("all"),
        p.value("cursor").map(str::to_owned),
    )?;
    emit(ctx, &text)
}

fn get(ctx: &mut Ctx<'_>, p: &Parsed) -> Result<(), CliError> {
    let client = ctx.api_client()?;
    let c = call(
        ctx,
        "GET",
        format!(
            "/topics/{}",
            taba_client::http::percent_encode(&p.positional[0])
        ),
    );
    emit(ctx, &client.call(&c)?.text())
}

/// `<n>` or `default` (which sends `null`).
fn nullable(p: &Parsed, name: &str) -> Result<Nullable<u64>, CliError> {
    match p.value(name) {
        None => Ok(Nullable::Keep),
        Some("default") => Ok(Nullable::Default),
        Some(_) => Ok(number(p, name)?.map_or(Nullable::Keep, Nullable::Set)),
    }
}

fn update(ctx: &mut Ctx<'_>, p: &Parsed) -> Result<(), CliError> {
    if p.flag("clear-tags") && p.has_values("tag") {
        return Err(CliError::usage("--clear-tags and --tag do not combine"));
    }
    if p.flag("clear-prefixes") && p.has_values("prefix") {
        return Err(CliError::usage(
            "--clear-prefixes and --prefix do not combine",
        ));
    }
    let update = TopicUpdate {
        tags: if p.flag("clear-tags") {
            Some(Vec::new())
        } else if p.has_values("tag") {
            Some(pairs(p, "tag")?)
        } else {
            None
        },
        prefixes: if p.flag("clear-prefixes") {
            Some(Vec::new())
        } else if p.has_values("prefix") {
            Some(p.values("prefix").into_iter().map(str::to_owned).collect())
        } else {
            None
        },
        idle_timeout: number(p, "idle-timeout")?,
        max_message_bytes: nullable(p, "max-message-bytes")?,
        ttl: nullable(p, "ttl")?,
        max_deliveries: nullable(p, "max-deliveries")?,
    };
    let mut body = update.to_json();
    let mut stream_fields = Vec::new();
    if let Some(n) = number(p, "partitions")? {
        stream_fields.push(format!("\"partitions\":{n}"));
    }
    match nullable(p, "max-bytes")? {
        Nullable::Keep => {}
        Nullable::Default => stream_fields.push("\"maxBytes\":null".to_owned()),
        Nullable::Set(n) => stream_fields.push(format!("\"maxBytes\":{n}")),
    }
    if !stream_fields.is_empty() {
        let joined = stream_fields.join(",");
        body = if body == "{}" {
            format!("{{{joined}}}")
        } else {
            format!("{},{joined}}}", body.trim_end_matches('}'))
        };
    }
    if body == "{}" {
        return Err(CliError::usage(
            "nothing to change: give at least one option (--tag, --ttl, ...)",
        ));
    }
    let client = ctx.api_client()?;
    let c = call(
        ctx,
        "PATCH",
        format!(
            "/topics/{}",
            taba_client::http::percent_encode(&p.positional[0])
        ),
    )
    .json_body(body);
    emit(ctx, &client.call(&c)?.text())
}

fn delete(ctx: &mut Ctx<'_>, p: &Parsed) -> Result<(), CliError> {
    let name = &p.positional[0];
    let if_empty = p.flag("if-empty");
    let question = if if_empty {
        format!("Remove the topic `{name}` if it holds no message?")
    } else {
        format!("Remove the topic `{name}` and all its messages?")
    };
    ctx.require_confirmation(p.flag("yes"), &question)?;
    let client = ctx.api_client()?;
    let mut c = call(
        ctx,
        "DELETE",
        format!("/topics/{}", taba_client::http::percent_encode(name)),
    );
    if if_empty {
        c = c.query("ifEmpty", "true");
    }
    c.recover = vec![(404, "topic.not-found")];
    client.call(&c)?;
    Ok(())
}

//! Transactions (doc 55): acks and publications that take effect all or none, in one call.

use taba_client::json;
use taba_client::Message;

use super::{call, emit};
use crate::app::{CliError, Command, Ctx};
use crate::args::{val, Parsed};

pub fn commands() -> Vec<Command> {
    vec![
        Command {
            path: &["transaction", "commit"],
            args: "",
            summary: "Acknowledges and publishes, all or none: --ack, --release and --dead-letter <topic>:<id>:<receiptToken>, --publish <topic>=<body> (each repeatable).",
            min_pos: 0,
            max_pos: 0,
            opts: vec![
                val("ack"),
                val("release"),
                val("dead-letter"),
                val("publish"),
            ],
            run: commit,
        },
        Command {
            path: &["transaction", "get"],
            args: "<id>",
            summary: "What became of a transaction this token sent: committed, committing or aborted.",
            min_pos: 1,
            max_pos: 1,
            opts: vec![],
            run: get,
        },
    ]
}

fn commit(ctx: &mut Ctx<'_>, p: &Parsed) -> Result<(), CliError> {
    let client = ctx.api_client()?;
    let mut tx = client.transaction();
    for option in ["ack", "release", "dead-letter"] {
        for given in p.values(option) {
            let (topic, message) = receipt(option, given)?;
            match option {
                "ack" => tx.ack(topic, &message),
                "release" => tx.release(topic, &message),
                _ => tx.dead_letter(topic, &message),
            };
        }
    }
    for given in p.values("publish") {
        let (topic, body) = given
            .split_once('=')
            .filter(|(topic, _)| !topic.is_empty())
            .ok_or_else(|| CliError::usage("--publish: use <topic>=<body>"))?;
        // What is not JSON goes as text, or a reader would get a body its content type denies.
        if json::validate(body).is_ok() {
            tx.publish_json(topic, body);
        } else {
            tx.publish_text(topic, body);
        }
    }
    if tx.is_empty() {
        return Err(CliError::usage(
            "give at least one of --ack, --release, --dead-letter and --publish",
        ));
    }
    match tx.commit() {
        Ok(result) => emit(ctx, &result.raw),
        Err(e) => {
            if e.status == 0 || e.status >= 500 {
                // The request may have been applied: only the id tells.
                let _ = writeln!(
                    ctx.err,
                    "the outcome is not known; ask with: taba-cli transaction get {}",
                    tx.id()
                );
            }
            Err(e.into())
        }
    }
}

/// `<topic>:<id>:<receiptToken>`, as `consume` printed them.
fn receipt<'a>(option: &str, given: &'a str) -> Result<(&'a str, Message), CliError> {
    let mut parts = given.splitn(3, ':');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(topic), Some(id), Some(token))
            if !topic.is_empty() && !id.is_empty() && !token.is_empty() =>
        {
            let message = Message::parse(&format!(
                "{{\"id\":{},\"receiptToken\":{}}}",
                json::quote(id),
                json::quote(token)
            ))?;
            Ok((topic, message))
        }
        _ => Err(CliError::usage(format!(
            "--{option}: use <topic>:<id>:<receiptToken>"
        ))),
    }
}

fn get(ctx: &mut Ctx<'_>, p: &Parsed) -> Result<(), CliError> {
    let path = format!(
        "/transactions/{}",
        taba_client::http::percent_encode(&p.positional[0])
    );
    let client = ctx.api_client()?;
    let c = call(ctx, "GET", &path);
    let text = client.call(&c)?.text();
    emit(ctx, &text)
}

// connectors/rust/client/examples/batches.rs
use taba_client::{BatchMessage, Client, Config, ConsumeOptions, Recreate, TopicRequest};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let url = std::env::var("TABA_URL").unwrap_or_else(|_| "http://localhost:8080".into());
    let mut config = Config::new(url);
    config.token = std::env::var("TABA_TOKEN").ok();
    let client = Client::new(config)?;

    let queue = TopicRequest {
        name: "readings".into(),
        topic_type: "queue".into(),
        ..TopicRequest::default()
    };
    client.create_or_update_topic(&queue, Recreate::Never)?;

    // Ten messages in one request; each item has its own result.
    let batch: Vec<BatchMessage> = (1..=10)
        .map(|i| BatchMessage {
            content_type: Some("text/plain; charset=utf-8".into()),
            ..BatchMessage::new(format!("reading-{i}"))
        })
        .collect();
    let results = client.publish_batch("readings", &batch)?;
    let published = results.iter().filter(|r| r.is_ok()).count();
    println!("published {published} messages in one call");

    let options = ConsumeOptions {
        max_messages: Some(10),
        wait_time: Some(5),
        ..ConsumeOptions::default()
    };
    let mut confirmed = 0;
    while confirmed < 10 {
        let messages = client.consume("readings", &options)?;
        if messages.is_empty() {
            continue;
        }
        let acks = client.ack_batch("readings", &messages)?; // one request for all of them
        confirmed += acks.iter().filter(|r| r.is_ok()).count();
        println!("confirmed {} in one call", messages.len());
    }
    println!("all {confirmed} confirmed");
    Ok(())
}

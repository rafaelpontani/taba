// connectors/rust/client/examples/pub_sub.rs
use taba_client::{Client, Config, ConsumeOptions, Recreate, TopicRequest};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let url = std::env::var("TABA_URL").unwrap_or_else(|_| "http://localhost:8080".into());
    let mut config = Config::new(url);
    config.token = std::env::var("TABA_TOKEN").ok();
    let client = Client::new(config)?;

    // One queue per system that wants the events, and a distributor that copies to every queue named "events-...".
    let topic = |name: &str, topic_type: &str, prefixes: &[&str]| TopicRequest {
        name: name.into(),
        topic_type: topic_type.into(),
        prefixes: prefixes.iter().map(|p| p.to_string()).collect(),
        ..TopicRequest::default()
    };
    client.create_or_update_topic(&topic("events-billing", "queue", &[]), Recreate::Never)?;
    client.create_or_update_topic(&topic("events-shipping", "queue", &[]), Recreate::Never)?;
    client.create_or_update_topic(
        &topic("events", "distributor", &["events-"]),
        Recreate::Never,
    )?;

    let published =
        client.publish_json("events", r#"{"event": "order-created", "order": 9001}"#)?;
    println!("copied to {} queues", published.matched.unwrap_or(0));

    let options = ConsumeOptions {
        wait_time: Some(5),
        ..ConsumeOptions::default()
    };
    for queue in ["events-billing", "events-shipping"] {
        for message in client.consume(queue, &options)? {
            println!("{queue} got {}", String::from_utf8_lossy(&message.body));
            client.ack(queue, &message.id, &message.receipt_token)?;
        }
    }
    Ok(())
}

// connectors/rust/client/examples/first_app.rs
use taba_client::{Client, Config, ConsumeOptions, Recreate, TopicRequest};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let url = std::env::var("TABA_URL").unwrap_or_else(|_| "http://localhost:8080".into());
    let mut config = Config::new(url);
    config.token = std::env::var("TABA_TOKEN").ok();
    let client = Client::new(config)?;

    // 1. Declare the queue: creates it, or leaves it as it is when it already exists.
    let queue = TopicRequest {
        name: "orders".into(),
        topic_type: "queue".into(),
        ..TopicRequest::default()
    };
    client.create_or_update_topic(&queue, Recreate::Never)?;

    // 2. Publish a JSON message.
    let published = client.publish_json("orders", r#"{"order": 9001}"#)?;
    println!("published {}", published.id.unwrap_or_default());

    // 3. Consume, waiting up to 5 s for a message (long polling), and confirm each one (ack).
    let options = ConsumeOptions {
        wait_time: Some(5),
        ..ConsumeOptions::default()
    };
    for message in client.consume("orders", &options)? {
        let body = String::from_utf8_lossy(&message.body);
        println!("received {body} (delivery {})", message.delivery_count);
        client.ack("orders", &message.id, &message.receipt_token)?;
        println!("confirmed");
    }
    Ok(())
}

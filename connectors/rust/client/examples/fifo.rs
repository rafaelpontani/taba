// connectors/rust/client/examples/fifo.rs
use taba_client::{Client, Config, ConsumeOptions, PublishOptions, Recreate, TopicRequest};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let url = std::env::var("TABA_URL").unwrap_or_else(|_| "http://localhost:8080".into());
    let mut config = Config::new(url);
    config.token = std::env::var("TABA_TOKEN").ok();
    let client = Client::new(config)?;

    let queue = TopicRequest {
        name: "payments".into(),
        topic_type: "queue".into(),
        fifo: Some(true),
        ..TopicRequest::default()
    };
    client.create_or_update_topic(&queue, Recreate::Never)?;

    // The order holds within a group; the deduplication id makes a repeated publication count once.
    let text = |deduplication_id: &str| PublishOptions {
        content_type: Some("text/plain; charset=utf-8".into()),
        group_id: Some("customer-42".into()),
        deduplication_id: Some(deduplication_id.into()),
        ..PublishOptions::default()
    };
    for (id, body) in [("p1", "debit 10"), ("p2", "credit 5"), ("p3", "debit 3")] {
        client.publish("payments", body.as_bytes(), &text(id))?;
    }
    let again = client.publish("payments", b"debit 10", &text("p1"))?;
    if again.duplicate == Some(true) {
        println!("the repeated publication was recognized as a duplicate");
    }

    let options = ConsumeOptions {
        max_messages: Some(10),
        wait_time: Some(5),
        ..ConsumeOptions::default()
    };
    let mut received = 0;
    while received < 3 {
        for message in client.consume("payments", &options)? {
            println!("received {}", String::from_utf8_lossy(&message.body));
            // The next one of the group is only delivered after this ack.
            client.ack("payments", &message.id, &message.receipt_token)?;
            received += 1;
        }
    }
    Ok(())
}

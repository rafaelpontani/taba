// connectors/rust/client/examples/work_queue.rs
use taba_client::{Client, Config, ConsumeOptions, Recreate, TopicRequest};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let url = std::env::var("TABA_URL").unwrap_or_else(|_| "http://localhost:8080".into());
    let mut config = Config::new(url);
    config.token = std::env::var("TABA_TOKEN").ok();
    let client = Client::new(config)?;

    // A queue whose messages go to its dead-letter queue after 3 deliveries without an ack.
    let queue = TopicRequest {
        name: "jobs".into(),
        topic_type: "queue".into(),
        max_deliveries: Some(3),
        ..TopicRequest::default()
    };
    client.create_or_update_topic(&queue, Recreate::Never)?;
    for job in ["job-1", "job-2", "job-3"] {
        client.publish_text("jobs", job)?;
    }

    // Each message taken stays invisible to the other consumers for 2 s.
    let options = ConsumeOptions {
        max_messages: Some(10),
        wait_time: Some(5),
        visibility_timeout: Some(2),
        ..ConsumeOptions::default()
    };
    let mut done = 0;
    while done < 3 {
        for message in client.consume("jobs", &options)? {
            let body = String::from_utf8_lossy(&message.body);
            if body == "job-2" && message.delivery_count == 1 {
                println!("job-2 failed, it will come back"); // no ack: back in the queue when the 2 s are over
                continue;
            }
            println!("done {body} (delivery {})", message.delivery_count);
            client.ack("jobs", &message.id, &message.receipt_token)?;
            done += 1;
        }
    }
    Ok(())
}

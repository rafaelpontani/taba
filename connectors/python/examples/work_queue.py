# connectors/python/examples/work_queue.py
import os

from taba import Client, TopicRequest

with Client(os.environ.get("TABA_URL", "http://localhost:8080"), token=os.environ.get("TABA_TOKEN")) as client:
    # A queue whose messages go to its dead-letter queue after 3 deliveries without an ack.
    client.create_or_update_topic(TopicRequest("jobs", "queue", max_deliveries=3))
    for job in ["job-1", "job-2", "job-3"]:
        client.publish_text("jobs", job)

    done = 0
    while done < 3:
        # Each message taken stays invisible to the other consumers for 2 s.
        for message in client.consume("jobs", max_messages=10, wait_time=5, visibility_timeout=2):
            if message.body_text == "job-2" and message.delivery_count == 1:
                print("job-2 failed, it will come back")  # no ack: back in the queue when the 2 s are over
                continue
            print(f"done {message.body_text} (delivery {message.delivery_count})")
            client.ack("jobs", message)
            done += 1

# connectors/python/examples/fifo.py
import os

from taba import Client, TopicRequest

with Client(os.environ.get("TABA_URL", "http://localhost:8080"), token=os.environ.get("TABA_TOKEN")) as client:
    client.create_or_update_topic(TopicRequest("payments", "queue", fifo=True))

    # The order holds within a group; the deduplication id makes a repeated publication count once.
    for dedup_id, body in [("p1", "debit 10"), ("p2", "credit 5"), ("p3", "debit 3")]:
        client.publish_text("payments", body, group_id="customer-42", deduplication_id=dedup_id)
    again = client.publish_text("payments", "debit 10", group_id="customer-42", deduplication_id="p1")
    if again.duplicate:
        print("the repeated publication was recognized as a duplicate")

    received = 0
    while received < 3:
        for message in client.consume("payments", max_messages=10, wait_time=5):
            print(f"received {message.body_text}")
            client.ack("payments", message)  # the next one of the group is only delivered after this ack
            received += 1

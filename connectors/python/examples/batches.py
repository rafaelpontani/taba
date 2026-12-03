# connectors/python/examples/batches.py
import os

from taba import BatchMessage, Client, TopicRequest

with Client(os.environ.get("TABA_URL", "http://localhost:8080"), token=os.environ.get("TABA_TOKEN")) as client:
    client.create_or_update_topic(TopicRequest("readings", "queue"))

    # Ten messages in one request; each item has its own result.
    batch = [BatchMessage(f"reading-{i}", content_type="text/plain; charset=utf-8") for i in range(1, 11)]
    results = client.publish_batch("readings", batch)
    print(f"published {sum(1 for r in results if r.ok)} messages in one call")

    confirmed = 0
    while confirmed < 10:
        messages = client.consume("readings", max_messages=10, wait_time=5)
        if not messages:
            continue
        acks = client.ack_batch("readings", messages)  # one request for all of them
        confirmed += sum(1 for r in acks if r.ok)
        print(f"confirmed {len(messages)} in one call")
    print(f"all {confirmed} confirmed")

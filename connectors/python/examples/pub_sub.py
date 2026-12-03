# connectors/python/examples/pub_sub.py
import os

from taba import Client, TopicRequest

with Client(os.environ.get("TABA_URL", "http://localhost:8080"), token=os.environ.get("TABA_TOKEN")) as client:
    # One queue per system that wants the events, and a distributor that copies to every queue named "events-...".
    client.create_or_update_topic(TopicRequest("events-billing", "queue"))
    client.create_or_update_topic(TopicRequest("events-shipping", "queue"))
    client.create_or_update_topic(TopicRequest("events", "distributor", prefixes=["events-"]))

    published = client.publish_json("events", {"event": "order-created", "order": 9001})
    print(f"copied to {published.matched} queues")

    for queue in ["events-billing", "events-shipping"]:
        for message in client.consume(queue, wait_time=5):
            print(f"{queue} got {message.body_text}")
            client.ack(queue, message)

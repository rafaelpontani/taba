# connectors/python/examples/first_app.py
import os

from taba import Client, TopicRequest

with Client(os.environ.get("TABA_URL", "http://localhost:8080"), token=os.environ.get("TABA_TOKEN")) as client:
    # 1. Declare the queue: creates it, or leaves it as it is when it already exists.
    client.create_or_update_topic(TopicRequest("orders", "queue"))

    # 2. Publish a JSON message.
    published = client.publish_json("orders", {"order": 9001})
    print(f"published {published.id}")

    # 3. Consume, waiting up to 5 s for a message (long polling), and confirm each one (ack).
    for message in client.consume("orders", wait_time=5):
        print(f"received {message.body_text} (delivery {message.delivery_count})")
        client.ack("orders", message)
        print("confirmed")

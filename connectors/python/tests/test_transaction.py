import asyncio
import base64
import json
import time
import unittest
import uuid
from typing import Any

from taba import Client, TabaError
from taba.aio import AsyncClient
from taba.models import parse_messages

from .support import DESTROY, ScriptedServer, message_json, reply

DONE = {
    "id": "t",
    "status": "committed",
    "results": [
        {"topic": "invoices", "id": "m9"},
        {"topic": "events", "deliveries": [{"topic": "log", "partition": 2, "offset": 7}]},
    ],
}


def message(message_id: str) -> Any:
    return parse_messages(json.dumps({"messages": [message_json(message_id, 1)]}))[0]


def poll(message_id: str) -> Any:
    return reply(200, {"messages": [message_json(message_id, {"n": 1})]})


def aborted() -> Any:
    return reply(409, {"code": "transaction.aborted", "message": "m"})


class TransactionTest(unittest.TestCase):
    def setUp(self) -> None:
        self.server = ScriptedServer()
        self.addCleanup(self.server.close)
        # The renewal of a handler asks for 40 s and never wakes up; the wait between two attempts is over at once.
        self.client = Client(
            self.server.url, max_attempts=3, _sleep=lambda s, token: token.wait(60) if s > 30 else None
        )
        self.addCleanup(self.client.close)

    # UC: UC-CNT-049
    def test_a_transaction_is_one_call_with_everything_in_it(self) -> None:
        self.server.reply(reply(200, DONE))
        tx = self.client.transaction()
        self.assertTrue(tx.is_empty)
        tx.ack("orders", message("m1")).release("orders", message("m2")).dead_letter("orders", message("m3"))
        tx.publish_text("invoices", "a", group_id="g", deduplication_id="d")
        tx.publish_json("events", {"n": 1})
        tx.publish("bytes", b"\x00\xff", content_type="application/octet-stream")
        self.assertEqual(self.server.requests, [], "nothing leaves before the commit")
        result = tx.commit()

        (sent,) = self.server.requests
        self.assertEqual((sent.method, sent.url), ("POST", "/transactions"))
        body = json.loads(sent.text)
        self.assertEqual(json.loads(base64.b64decode(body["publish"][1].pop("body"))), {"n": 1})
        self.assertEqual(
            body,
            {
                "id": tx.id,
                "settle": [
                    {"topic": "orders", "id": "m1", "receiptToken": "rt-m1", "action": "ack"},
                    {"topic": "orders", "id": "m2", "receiptToken": "rt-m2", "action": "release"},
                    {"topic": "orders", "id": "m3", "receiptToken": "rt-m3", "action": "deadLetter"},
                ],
                "publish": [
                    {
                        "topic": "invoices",
                        "body": "YQ==",
                        "bodyEncoding": "base64",
                        "contentType": "text/plain; charset=utf-8",
                        "groupId": "g",
                        "deduplicationId": "d",
                    },
                    {"topic": "events", "bodyEncoding": "base64", "contentType": "application/json"},
                    {
                        "topic": "bytes",
                        "body": "AP8=",
                        "bodyEncoding": "base64",
                        "contentType": "application/octet-stream",
                    },
                ],
            },
        )
        self.assertEqual(result.status, "committed")
        self.assertEqual(result.results[0].id, "m9")
        self.assertEqual(result.results[1].deliveries[0].partition, 2)
        self.assertEqual(result.results[1].deliveries[0].offset, 7)

    # UC: UC-CNT-049
    def test_the_id_is_a_guid_v7_of_now_and_no_two_are_the_same(self) -> None:
        ids = {self.client.transaction().id for _ in range(1000)}
        self.assertEqual(len(ids), 1000)
        for text in ids:
            guid = uuid.UUID(text)
            self.assertEqual((guid.version, guid.variant, str(guid)), (7, uuid.RFC_4122, text))
            self.assertLess(abs(time.time() - (guid.int >> 80) / 1000), 60)

    # UC: UC-CNT-049
    def test_a_commit_with_no_answer_is_sent_again_with_the_same_id_and_content(self) -> None:
        self.server.reply(
            reply(503, {"code": "cluster.quorum-lost"}),
            DESTROY,
            DESTROY,
            reply(202, {"id": "t", "status": "committing", "results": []}),
        )
        tx = self.client.transaction().publish_text("invoices", "a")
        self.assertEqual(tx.commit().status, "committing", "not an error")
        self.assertEqual(len(self.server.requests), 4)
        self.assertEqual(len({r.text for r in self.server.requests}), 1)

        # A refusal is not sent again.
        self.server.reply(aborted())
        with self.assertRaises(TabaError) as refused:
            tx.commit()
        self.assertEqual(refused.exception.code, "transaction.aborted")
        self.assertEqual(len(self.server.requests), 5)

        self.server.reply(reply(200, {"id": "t", "status": "aborted", "results": []}))
        self.assertEqual(self.client.get_transaction(tx.id).status, "aborted")
        self.assertEqual(self.server.requests[5].url, "/transactions/" + tx.id)

    # UC: UC-CNT-050
    def test_a_handler_that_uses_the_transaction_acknowledges_in_it(self) -> None:
        self.server.reply(poll("m1"), reply(200, DONE))
        self.client.consume_json("orders", lambda c: c.transaction.publish_json("invoices", c.body))
        self.assertEqual([r.method for r in self.server.requests], ["GET", "POST"], "no ack of its own")
        sent = json.loads(self.server.requests[1].text)
        self.assertEqual(sent["settle"][0]["receiptToken"], "rt-m1")
        self.assertEqual(sent["publish"][0]["topic"], "invoices")

        # The message stays, and what was published goes out.
        def keep(context: Any) -> None:
            context.transaction.publish_text("invoices", "a")
            context.delete = False

        self.server.reply(poll("m2"), reply(200, DONE))
        self.client.consume_with("orders", keep)
        self.assertEqual(json.loads(self.server.requests[3].text)["settle"], [])

        # An exception publishes nothing, and an aborted transaction is an exception of the call.
        def fail(context: Any) -> None:
            context.transaction.publish_text("invoices", "a")
            raise RuntimeError("no")

        self.server.reply(poll("m3"))
        with self.assertRaises(RuntimeError):
            self.client.consume_with("orders", fail)
        self.assertEqual(len(self.server.requests), 5)
        self.server.reply(poll("m4"), aborted())
        with self.assertRaises(TabaError) as refused:
            self.client.consume_with("orders", lambda c: c.transaction.publish_text("invoices", "a"))
        self.assertEqual(refused.exception.code, "transaction.aborted")

    # UC: UC-CNT-050
    def test_the_asyncio_client_has_the_same_transaction(self) -> None:
        self.server.reply(poll("m1"), reply(200, DONE), reply(200, DONE), reply(200, DONE))

        async def handler(context: Any) -> None:
            context.transaction.publish_text("invoices", "a")

        async def run() -> None:
            async with AsyncClient(self.server.url) as client:
                await client.consume_with("orders", handler)
                result = await client.transaction().ack("orders", message("m2")).commit()
                self.assertEqual(result.status, "committed")
                self.assertEqual((await client.get_transaction("t")).status, "committed")

        asyncio.run(run())
        self.assertEqual([r.method for r in self.server.requests], ["GET", "POST", "POST", "GET"])
        self.assertEqual(json.loads(self.server.requests[1].text)["settle"][0]["id"], "m1")

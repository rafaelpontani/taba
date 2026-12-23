"""Transactions (doc 55): messages to acknowledge and messages to publish that take effect all or none, in one call."""

import base64
import json
import os
import time
from typing import Any, Callable, Dict, List, Optional, TypeVar, Union

from .cancel import CancelToken
from .errors import TabaError
from .models import BatchMessage, Message, TransactionResult

Self = TypeVar("Self", bound="TransactionBuilder")


def new_id() -> str:
    """A GUID v7: the instant, and random bits."""
    data = bytearray(int(time.time() * 1000).to_bytes(6, "big") + os.urandom(10))
    data[6] = 0x70 | (data[6] & 0x0F)
    data[8] = 0x80 | (data[8] & 0x3F)
    text = data.hex()
    return "-".join((text[:8], text[8:12], text[12:16], text[16:20], text[20:]))


def publish_item(message: BatchMessage) -> Dict[str, Any]:
    """The bytes of a message to publish, in base64, with what was given besides them."""
    body = message.body.encode("utf-8") if isinstance(message.body, str) else bytes(message.body)
    item: Dict[str, Any] = {"body": base64.b64encode(body).decode("ascii"), "bodyEncoding": "base64"}
    if message.content_type is not None:
        item["contentType"] = message.content_type
    if message.group_id is not None:
        item["groupId"] = message.group_id
    if message.deduplication_id is not None:
        item["deduplicationId"] = message.deduplication_id
    return item


class TransactionBuilder:
    """What `Transaction` and `taba.aio.AsyncTransaction` have in common: everything but the commit."""

    def __init__(self, serializer: Any) -> None:
        self._serializer = serializer
        self._settle: List[Dict[str, Any]] = []
        self._publish: List[Dict[str, Any]] = []
        #: GUID v7. The server remembers what became of it for `transactions.retention` (1 h).
        self.id = new_id()

    @property
    def is_empty(self) -> bool:
        """Nothing was added to it."""
        return not self._settle and not self._publish

    def ack(self: Self, topic: str, message: Message) -> Self:
        """The message leaves the queue."""
        return self._add(topic, message, "ack")

    def release(self: Self, topic: str, message: Message) -> Self:
        """The message goes back to the queue, ready at once."""
        return self._add(topic, message, "release")

    def dead_letter(self: Self, topic: str, message: Message) -> Self:
        """The message goes to the queue's dead-letter. Not on a FIFO queue."""
        return self._add(topic, message, "deadLetter")

    def _add(self: Self, topic: str, message: Message, action: str) -> Self:
        self._settle.append(
            {"topic": topic, "id": message.id, "receiptToken": message.receipt_token, "action": action}
        )
        return self

    def publish(
        self: Self,
        topic: str,
        body: Union[bytes, bytearray, memoryview, str],
        *,
        content_type: Optional[str] = None,
        group_id: Optional[str] = None,
        deduplication_id: Optional[str] = None,
    ) -> Self:
        """Publishes bytes (a `str` is sent as UTF-8) on a queue, a FIFO queue or a distributor."""
        item: Dict[str, Any] = {"topic": topic}
        item.update(publish_item(BatchMessage(body, content_type, group_id, deduplication_id)))
        self._publish.append(item)
        return self

    def publish_json(self: Self, topic: str, value: Any, **options: Any) -> Self:
        """Serializes the value now: what changes in it later does not change the message."""
        if value is None:
            raise TabaError.client("client.invalid-request", "value is required")
        try:
            text = self._serializer.dumps(value)
        except (TypeError, ValueError) as e:
            raise TabaError.client("client.invalid-request", "cannot serialize the value: %s" % e)
        options["content_type"] = "application/json"
        return self.publish(topic, text, **options)

    def publish_text(self: Self, topic: str, text: str, **options: Any) -> Self:
        """Publishes a text (`text/plain; charset=utf-8`)."""
        options["content_type"] = "text/plain; charset=utf-8"
        return self.publish(topic, text, **options)

    def _json(self) -> str:
        body = {"id": self.id, "settle": self._settle, "publish": self._publish}
        return json.dumps(body, separators=(",", ":"), ensure_ascii=False)


class Transaction(TransactionBuilder):
    """
    A transaction being put together. It lives only in memory until `commit`: a process that stops before it left
    nothing behind. It is born with its `id`, so a commit that got no answer is sent again, by the connector or by the
    caller, and is applied once.
    """

    def __init__(self, commit: Callable[[str, Optional[CancelToken]], TransactionResult], serializer: Any) -> None:
        super().__init__(serializer)
        self._commit = commit

    def commit(self, *, cancel: Optional[CancelToken] = None) -> TransactionResult:
        """
        `POST /transactions`. A 503, a 502, a 504 and a failure of the network are repeated with the same `id`, and
        calling it again after an error is safe while the server remembers it. A `status` of `committing` is not an
        error: it was decided and the server goes on applying it. `409 transaction.aborted` says that nothing was
        applied: a message was no longer this consumer's.
        """
        return self._commit(self._json(), cancel)

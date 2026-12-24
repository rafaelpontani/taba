//! The queues of a transaction (`engine/txn/queues.rs`), over the same two phases by quorum of any message. Everything
//! here may come again after a crash of the coordinator.

use futures_util::future::BoxFuture;

use super::*;
use crate::engine::messages::held::receipt_of;
use crate::engine::messages::{MessageInfo, REJECTED_REASON};
use crate::engine::txn::queues::{FifoMessage, HeldMessage, QueueMessage, Queues};

impl ClusterMessages {
    /// Runs the plans that could be made, as one group, and puts each result back in the item's place.
    async fn run_planned(
        &self,
        planned: Vec<Result<Plan, TabaError>>,
    ) -> Vec<Result<(), TabaError>> {
        let mut plans = Vec::with_capacity(planned.len());
        let slots: Vec<Option<TabaError>> = planned
            .into_iter()
            .map(|plan| match plan {
                Ok(plan) => {
                    plans.push(plan);
                    None
                }
                Err(error) => Some(error),
            })
            .collect();
        let mut ran = coordinator::run_many(&self.service, plans)
            .await
            .into_iter();
        slots
            .into_iter()
            .map(|slot| match slot {
                Some(error) => Err(error),
                None => ran.next().unwrap_or_else(|| Err(TabaError::internal())),
            })
            .collect()
    }

    fn held_route(&self, item: &HeldMessage) -> Result<(u64, usize), TabaError> {
        let view = self.messages.queue_view(&item.topic)?;
        self.route_of(&view, &item.id, receipt_of(&item.token))
    }

    fn held_plan(
        &self,
        item: &HeldMessage,
        kind: VisibilityKind,
        until_ms: u64,
    ) -> Result<Plan, TabaError> {
        crate::cluster::protocol::validate_message_path(&item.topic, &item.id)?;
        let route = self.held_route(item)?;
        let coordinator_id = self.service.node_id().to_owned();
        let step = |step| Request::Visibility {
            topic: item.topic.clone(),
            id: item.id.clone(),
            step,
        };
        self.operation_plan(
            &item.topic,
            route,
            |op| {
                step(Step::Register(VisibilityRegisterRequest {
                    operation_id: op.to_owned(),
                    coordinator_id: coordinator_id.clone(),
                    kind,
                    invisible_until_ms: until_ms,
                    receipt_token: item.token.clone(),
                    delivery_count: None,
                }))
            },
            |_, op| step(Step::Commit(op)),
            |_, op| step(Step::Rollback(op)),
            &self.service.new_operation_id(),
        )
    }

    fn decided_publish_plan(&self, item: &QueueMessage) -> Result<Plan, TabaError> {
        let coordinator_id = self.service.node_id().to_owned();
        let step = |step| Request::Write {
            topic: item.topic.clone(),
            id: item.id.clone(),
            step,
        };
        self.operation_plan(
            &item.topic,
            (message_position(&item.id), 1),
            |op| {
                step(Step::Register(MessageRegisterRequest {
                    operation_id: op.to_owned(),
                    coordinator_id: coordinator_id.clone(),
                    kind: WriteKind::Transaction,
                    message: MessageRecord {
                        id: item.id.clone(),
                        topic: item.topic.clone(),
                        body: item.body.clone(),
                        content_type: item.content_type.clone(),
                        group_id: item.group_id.clone(),
                        deduplication_id: None,
                        delivery_count: 0,
                        invisible_until_ms: (item.invisible_until_ms > 0)
                            .then_some(item.invisible_until_ms),
                        receipt_token: None,
                        dead_lettered_ms: None,
                        dead_letter_reason: None,
                        delete_at_ms: None,
                    },
                    source_topic: None,
                }))
            },
            |_, op| step(Step::Commit(op)),
            |_, op| step(Step::Rollback(op)),
            &self.service.new_operation_id(),
        )
    }

    /// The move of a held message to the dead-letter, on its owner. Nothing when it is no longer held with the token.
    async fn dead_letter_held(&self, item: HeldMessage) -> Result<(), TabaError> {
        let messages = self.messages.clone();
        let (topic, id) = (item.topic.clone(), item.id.clone());
        let found = tokio::task::spawn_blocking(move || messages.message_info(&topic, &id))
            .await
            .map_err(|_| TabaError::internal())??;
        match found {
            Some(MessageInfo { meta, .. })
                if meta.receipt_token.as_deref() == Some(item.token.as_str()) =>
            {
                self.move_to_dead_letter_because(&item.topic, &item.id, REJECTED_REASON)
                    .await
            }
            Some(_) => Ok(()),
            None if self
                .service
                .owners_of(message_position(&item.id))?
                .first()
                .is_some_and(|owner| self.service.is_self(owner)) =>
            {
                Ok(())
            }
            // Not the owner any more: whoever asked finds the new one.
            None => Err(delivery_unavailable()),
        }
    }
}

impl Queues for ClusterMessages {
    fn publish(&self, items: Vec<QueueMessage>) -> BoxFuture<'_, Vec<Result<(), TabaError>>> {
        Box::pin(async move {
            let planned = items
                .iter()
                .map(|item| self.decided_publish_plan(item))
                .collect();
            self.run_planned(planned).await
        })
    }

    fn publish_fifo(&self, item: FifoMessage) -> BoxFuture<'_, Result<(String, bool), TabaError>> {
        Box::pin(async move {
            let view = self.messages.queue_view(&item.topic)?;
            let request = PublishRequest {
                body: item.body,
                content_type: Some(item.content_type),
                group_id: Some(item.group_id),
                deduplication_id: Some(item.deduplication_id),
                delay_secs: None,
                routing: Default::default(),
            };
            self.publish_fifo(&view, &request).await
        })
    }

    fn hold(&self, items: Vec<HeldMessage>) -> BoxFuture<'_, Vec<Result<(), TabaError>>> {
        Box::pin(async move {
            let planned = items
                .iter()
                .map(|item| self.held_plan(item, VisibilityKind::Hold, 0))
                .collect();
            self.run_planned(planned).await
        })
    }

    fn unhold(
        &self,
        items: Vec<HeldMessage>,
        until_ms: Option<u64>,
    ) -> BoxFuture<'_, Vec<Result<(), TabaError>>> {
        Box::pin(async move {
            let planned = items
                .iter()
                .map(|item| self.held_plan(item, VisibilityKind::Unhold, until_ms.unwrap_or(0)))
                .collect();
            self.run_planned(planned).await
        })
    }

    fn ack(&self, items: Vec<HeldMessage>) -> BoxFuture<'_, Vec<Result<(), TabaError>>> {
        Box::pin(async move {
            let planned = items
                .iter()
                .map(|item| {
                    crate::cluster::protocol::validate_message_path(&item.topic, &item.id)?;
                    let route = self.held_route(item)?;
                    self.ack_plan(&item.topic, &item.id, &item.token, route)
                })
                .collect();
            self.run_planned(planned).await
        })
    }

    fn owner(&self, item: &HeldMessage) -> Result<String, TabaError> {
        let (position, _) = self.held_route(item)?;
        self.service
            .owners_of(position)?
            .into_iter()
            .next()
            .map(|owner| owner.node_id)
            .ok_or_else(delivery_unavailable)
    }

    fn dead_letter(&self, item: HeldMessage) -> BoxFuture<'_, Result<(), TabaError>> {
        Box::pin(self.dead_letter_held(item))
    }
}

use std::time::SystemTime;

use async_graphql::SimpleObject;
use sui_sdk::rpc_types::SuiTransactionBlockResponse;
use sui_types::full_checkpoint_content::{CheckpointData, CheckpointTransaction};

use super::primitives::GraphQLAddress;

/// GraphQL representation of a Sui Checkpoint.
#[derive(SimpleObject)]
pub struct GraphQLTransactionList {
    pub transactions: Vec<GraphQLSuiTransaction>,
}

impl From<Vec<SuiTransactionBlockResponse>> for GraphQLTransactionList {
    fn from(txs: Vec<SuiTransactionBlockResponse>) -> Self {
        GraphQLTransactionList {
            transactions: txs.into_iter().map(|tx| tx.into()).collect(),
        }
    }
}

impl From<Vec<CheckpointData>> for GraphQLTransactionList {
    fn from(pts: Vec<CheckpointData>) -> Self {
        GraphQLTransactionList {
            transactions: pts
                .into_iter()
                .flat_map(|pt| {
                    pt.transactions
                        .into_iter()
                        .map(move |tx| (pt.checkpoint_summary.timestamp_ms, tx).into())
                })
                .collect(),
        }
    }
}

impl From<CheckpointData> for GraphQLTransactionList {
    fn from(pt: CheckpointData) -> Self {
        GraphQLTransactionList {
            transactions: pt
                .transactions
                .into_iter()
                .map(move |tx| (pt.checkpoint_summary.timestamp_ms, tx).into())
                .collect(),
        }
    }
}

/// GraphQL representation of a Sui Transaction.
#[derive(SimpleObject)]
pub struct GraphQLSuiTransaction {
    pub timestamp: u64,
    pub objects: Vec<GraphQLAddress>,
}

impl From<(CheckpointTransaction, SystemTime)> for GraphQLSuiTransaction {
    fn from(data: (CheckpointTransaction, SystemTime)) -> Self {
        let (transaction, system_time) = data;
        let timestamp = system_time
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default() // TODO: Handle error
            .as_millis() as u64;

        let objects = transaction
            .changed_objects()
            .map(|(obj, _)| obj.id().into())
            .collect();

        GraphQLSuiTransaction { timestamp, objects }
    }
}

impl From<SuiTransactionBlockResponse> for GraphQLSuiTransaction {
    fn from(transaction: SuiTransactionBlockResponse) -> Self {
        let timestamp = transaction.timestamp_ms.unwrap_or_default();

        // Extract object keys from the transaction
        let objects = transaction
            .object_changes
            .unwrap_or_default()
            .into_iter()
            .map(|obj| obj.object_id().into())
            .collect();

        GraphQLSuiTransaction { timestamp, objects }
    }
}

type CheckpointTimestamp = u64;

impl From<(CheckpointTimestamp, CheckpointTransaction)> for GraphQLSuiTransaction {
    fn from(pair: (CheckpointTimestamp, CheckpointTransaction)) -> Self {
        let (timestamp, transaction) = pair;

        // Extract object keys from the transaction
        let mut objects = transaction
            .changed_objects()
            .map(|(obj, _)| obj.id().into())
            .collect::<Vec<_>>();

        // Fetch created objects
        transaction.created_objects().for_each(|obj| {
            objects.push(obj.id().into());
        });

        GraphQLSuiTransaction { timestamp, objects }
    }
}

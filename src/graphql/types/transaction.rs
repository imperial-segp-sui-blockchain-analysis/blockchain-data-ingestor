use async_graphql::SimpleObject;
use sui_sdk::rpc_types::SuiTransactionBlockResponse;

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

/// GraphQL representation of a Sui Transaction.
#[derive(SimpleObject)]
pub struct GraphQLSuiTransaction {
    pub timestamp: u64,
    pub objects: Vec<GraphQLAddress>,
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

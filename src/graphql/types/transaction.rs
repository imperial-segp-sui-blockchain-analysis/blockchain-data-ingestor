use async_graphql::SimpleObject;
use sui_types::{
    full_checkpoint_content::CheckpointTransaction, messages_checkpoint::CertifiedCheckpointSummary,
};

use super::{gas_report::GasReport, objects::GraphQLSuiObjects, primitives::GraphQLAddress};

type CheckpointTimestamp = u64;

/// GraphQL representation of a Sui Transaction.
#[derive(SimpleObject)]
pub struct GraphQLSuiTransaction {
    pub transaction_id: String,
    pub sender: GraphQLAddress,
    pub timestamp: CheckpointTimestamp,
    pub objects: GraphQLSuiObjects,
    pub gas_report: GasReport,
}

impl From<(CertifiedCheckpointSummary, CheckpointTransaction)> for GraphQLSuiTransaction {
    fn from(pair: (CertifiedCheckpointSummary, CheckpointTransaction)) -> Self {
        let (summary, transaction) = pair;

        let timestamp = summary.timestamp_ms;
        let gas_report = summary.into();
        let sender = transaction.clone().transaction.sender_address().into();

        let objects = transaction.clone().into();

        let transaction_id = transaction.transaction.digest().to_string();

        GraphQLSuiTransaction {
            transaction_id,
            sender,
            timestamp,
            objects,
            gas_report,
        }
    }
}

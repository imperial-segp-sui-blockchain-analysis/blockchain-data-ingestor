use async_graphql::SimpleObject;
use sui_types::{
    full_checkpoint_content::CheckpointTransaction, messages_checkpoint::CertifiedCheckpointSummary,
};

use super::{gas_report::GasReport, objects::GraphQLSuiObjects, primitives::GraphQLAddress};

type CheckpointTimestamp = u64;

/// GraphQL representation of a Sui Transaction.
#[derive(SimpleObject)]
pub struct GraphQLSuiTransaction {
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

        let objects = transaction.into();

        GraphQLSuiTransaction {
            sender,
            timestamp,
            objects,
            gas_report,
        }
    }
}

// TODO: Make sure to write unit tests to ensure that we properly parse object data from the transaction

use async_graphql::SimpleObject;
use sui_types::{
    full_checkpoint_content::CheckpointTransaction, messages_checkpoint::CertifiedCheckpointSummary,
};

use super::{gas_report::GasReport, primitives::GraphQLAddress};

/// GraphQL representation of a Sui Transaction.
type CheckpointTimestamp = u64;

#[derive(SimpleObject)]
pub struct GraphQLSuiTransaction {
    pub timestamp: CheckpointTimestamp,
    pub objects: Vec<GraphQLAddress>,
    pub gas_report: GasReport,
}

impl From<(CertifiedCheckpointSummary, CheckpointTransaction)> for GraphQLSuiTransaction {
    fn from(pair: (CertifiedCheckpointSummary, CheckpointTransaction)) -> Self {
        let (summary, transaction) = pair;

        let timestamp = summary.timestamp_ms;
        let gas_report = summary.into();

        // Extract object keys from the transaction
        let mut objects = transaction
            .changed_objects()
            .map(|(obj, _)| obj.id().into())
            .collect::<Vec<_>>();

        // Fetch created objects
        transaction.created_objects().for_each(|obj| {
            objects.push(obj.id().into());
        });

        GraphQLSuiTransaction {
            timestamp,
            objects,
            gas_report,
        }
    }
}

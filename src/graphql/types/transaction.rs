use async_graphql::SimpleObject;
use sui_types::{
    full_checkpoint_content::CheckpointTransaction, messages_checkpoint::CertifiedCheckpointSummary,
};

use super::{gas_report::GasReport, primitives::GraphQLAddress};

/// GraphQL representation of a Sui Transaction.
type CheckpointTimestamp = u64;

#[derive(SimpleObject)]
pub struct GraphQLSuiTransaction {
    pub sender: GraphQLAddress,
    pub timestamp: CheckpointTimestamp,
    // This may include unwrapped objects
    pub new_objects: Vec<GraphQLAddress>,
    // Objects which have been mutated but not deleted or created
    pub mutated_objects: Vec<GraphQLAddress>,
    // Objects which have been deleted, and can not be recovered
    // Wrapped objects are similair to deleted objects in that they can not be directly accessed
    // However, they can later be unwrapped and recovered
    pub deleted_and_wrapped_objects: Vec<GraphQLAddress>,
    pub gas_report: GasReport,
}

impl From<(CertifiedCheckpointSummary, CheckpointTransaction)> for GraphQLSuiTransaction {
    fn from(pair: (CertifiedCheckpointSummary, CheckpointTransaction)) -> Self {
        let (summary, transaction) = pair;

        let timestamp = summary.timestamp_ms;
        let gas_report = summary.into();
        let sender = transaction.clone().transaction.sender_address().into();

        // Extract object keys from the transaction
        let mutated_objects = transaction
            .clone()
            .changed_objects()
            // FIlter out unwrapped objects or created objects
            .filter_map(|(obj, new)| new.map(|_| obj.id().into()))
            .collect::<Vec<_>>();

        // Fetch created objects
        let new_objects = transaction
            .created_objects()
            .map(|obj| obj.id().into())
            .collect::<Vec<_>>();

        let deleted_and_wrapped_objects = transaction
            .removed_object_refs_post_version()
            .map(|(obj, _, _)| obj.into())
            .collect::<Vec<_>>();

        GraphQLSuiTransaction {
            sender,
            timestamp,
            new_objects,
            mutated_objects,
            deleted_and_wrapped_objects,
            gas_report,
        }
    }
}

// TODO: Make sure to write unit tests to ensure that we properly parse object data from the transaction

use async_graphql::SimpleObject;
use sui_sdk::rpc_types::Checkpoint;

/// GraphQL representation of a Sui Checkpoint.
#[derive(SimpleObject)]
pub struct GraphQLSuiCheckpoint {
    pub sequence_number: u64,
    // Add other fields from Checkpoint if necessary.
    // Example:
    // pub digest: String,
}

impl From<Checkpoint> for GraphQLSuiCheckpoint {
    fn from(checkpoint: Checkpoint) -> Self {
        GraphQLSuiCheckpoint {
            sequence_number: checkpoint.sequence_number,
            // Map additional fields here.
            // Example:
            // digest: checkpoint.digest.to_string(),
        }
    }
}

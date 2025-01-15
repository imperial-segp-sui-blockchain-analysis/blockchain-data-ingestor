use crate::graphql::types::sui::GraphQLSuiCheckpoint;
use crate::rpc::sui_rpc::{fetch_checkpoint, fetch_timeframe};
use async_graphql::{EmptyMutation, EmptySubscription, Object, Schema};

#[derive(Default)]
pub struct QueryRoot;

#[Object]
impl QueryRoot {
    async fn hello(&self) -> &str {
        "Hello, SUI Blockchain!"
    }

    async fn checkpoint(&self, sequence_number: u64, use_testnet: bool) -> GraphQLSuiCheckpoint {
        let checkpoint = fetch_checkpoint(sequence_number, use_testnet)
            .await
            .unwrap();
        checkpoint.into() // Convert to `GraphQLSuiCheckpoint`
    }

    async fn checkpoints(
        &self,
        start_timestamp_ms: u64,
        end_timestamp_ms: u64,
        use_testnet: bool,
    ) -> Vec<GraphQLSuiCheckpoint> {
        let checkpoints = fetch_timeframe(start_timestamp_ms, end_timestamp_ms, use_testnet)
            .await
            .unwrap();
        checkpoints
            .into_iter()
            .map(|checkpoint| checkpoint.into())
            .collect()
    }
}

pub type AppSchema = Schema<QueryRoot, EmptyMutation, EmptySubscription>;
pub fn create_schema() -> AppSchema {
    Schema::build(QueryRoot, EmptyMutation, EmptySubscription).finish()
}

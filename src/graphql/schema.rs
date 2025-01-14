use async_graphql::{EmptyMutation, EmptySubscription, Object, Schema};
use crate::rpc::sui_rpc::fetch_checkpoint;
use crate::graphql::types::sui::GraphQLSuiCheckpoint;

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
}

pub type AppSchema = Schema<QueryRoot, EmptyMutation, EmptySubscription>;
pub fn create_schema() -> AppSchema {
    Schema::build(QueryRoot, EmptyMutation, EmptySubscription).finish()
}
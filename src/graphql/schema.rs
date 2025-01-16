use crate::rpc::sui_rpc::{fetch_checkpoint, fetch_timeframe};
use crate::{
    graphql::types::transaction::GraphQLTransactionList,
    rpc::sui_rpc::fetch_checkpoint_transaction_multiple,
};
use async_graphql::{EmptyMutation, EmptySubscription, Object, Schema};

use eyre::Result;

#[derive(Default)]
pub struct QueryRoot;

#[Object]
impl QueryRoot {
    async fn hello(&self) -> &str {
        "Hello, SUI Blockchain!"
    }

    #[allow(non_snake_case)]
    async fn singleSnapshot(
        &self,
        sequence_number: u64,
        use_testnet: bool,
    ) -> Result<GraphQLTransactionList> {
        let checkpoint = fetch_checkpoint(sequence_number, use_testnet).await?;

        // Fetch transactions from the checkpoint
        let transactions =
            fetch_checkpoint_transaction_multiple(checkpoint.transactions, use_testnet).await;
        let transactions = transactions?;

        Ok(transactions.into()) // Convert to `GraphQLTransactionList`
    }

    async fn snapshot(
        &self,
        start_timestamp_ms: u64,
        end_timestamp_ms: u64,
        use_testnet: bool,
    ) -> Result<GraphQLTransactionList> {
        let checkpoints =
            fetch_timeframe(start_timestamp_ms, end_timestamp_ms, use_testnet).await?;

        let transactions = checkpoints
            .into_iter()
            .flat_map(|chckpoint| chckpoint.transactions)
            .collect();

        // Fetch transactions from the checkpoints
        let transactions = fetch_checkpoint_transaction_multiple(transactions, use_testnet).await?;

        Ok(transactions.into()) // Convert to `GraphQLTransactionList`
    }
}

pub type AppSchema = Schema<QueryRoot, EmptyMutation, EmptySubscription>;
pub fn create_schema() -> AppSchema {
    Schema::build(QueryRoot, EmptyMutation, EmptySubscription).finish()
}

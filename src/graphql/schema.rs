use crate::sui_rpc::indexer::fetch_timeframe_transactions_indexer;
use crate::sui_rpc::json_rpc::{fetch_checkpoint, fetch_timeframe};
use crate::{
    graphql::types::transaction::GraphQLTransactionList,
    sui_rpc::json_rpc::fetch_checkpoint_transaction_multiple,
};
use async_graphql::{EmptyMutation, EmptySubscription, Object, Schema};

use anyhow::Result;

#[derive(Default)]
pub struct QueryRoot;

#[Object]
impl QueryRoot {
    #[allow(non_snake_case)]
    async fn singleSnapshot(&self, sequence_number: u64) -> Result<GraphQLTransactionList> {
        let checkpoint = fetch_checkpoint(sequence_number).await?;

        // Fetch transactions from the checkpoint
        let transactions = fetch_checkpoint_transaction_multiple(checkpoint.transactions).await;
        let transactions = transactions?;

        Ok(transactions.into()) // Convert to `GraphQLTransactionList`
    }

    #[allow(non_snake_case)]
    async fn snapshotRpc(
        &self,
        start_timestamp_ms: u64,
        end_timestamp_ms: u64,
    ) -> Result<GraphQLTransactionList> {
        let checkpoints = fetch_timeframe(start_timestamp_ms, end_timestamp_ms).await?;

        let transactions = checkpoints
            .into_iter()
            .flat_map(|chckpoint| chckpoint.transactions)
            .collect();

        // Fetch transactions from the checkpoints
        let transactions = fetch_checkpoint_transaction_multiple(transactions).await?;

        Ok(transactions.into()) // Convert to `GraphQLTransactionList`
    }

    async fn snapshot(
        &self,
        start_timestamp_ms: u64,
        end_timestamp_ms: u64,
    ) -> Result<GraphQLTransactionList> {
        println!(
            "Fetching transactions from {} to {}",
            start_timestamp_ms, end_timestamp_ms
        );
        let (executor, mut receiver, _sender) =
            fetch_timeframe_transactions_indexer(start_timestamp_ms, end_timestamp_ms)
                .await
                .unwrap();

        // Print all checkpoint sequence numbers
        let task = tokio::spawn(async move {
            let mut checkpoints = vec![];
            while let Some(checkpoint) = receiver.recv().await {
                checkpoints.push(checkpoint);
            }
            checkpoints
        });
        let _ = executor.await;

        Ok(task.await?.into()) // Convert to `GraphQLTransactionList`
    }
}

pub type AppSchema = Schema<QueryRoot, EmptyMutation, EmptySubscription>;
pub fn create_schema() -> AppSchema {
    Schema::build(QueryRoot, EmptyMutation, EmptySubscription).finish()
}

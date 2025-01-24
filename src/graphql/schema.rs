use crate::graphql::types::transaction_list::GraphQLTransactionList;
use crate::sui_rpc::indexer::fetch_timeframe_transactions_indexer;
use anyhow::Result;
use async_graphql::{EmptyMutation, Object, Schema, Subscription};
use futures::Stream;

#[derive(Default)]
pub struct QueryRoot;

#[Object]
impl QueryRoot {
    #[allow(non_snake_case)]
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

        let task = tokio::spawn(async move {
            let mut checkpoints: Vec<GraphQLTransactionList> = vec![];
            while let Some(checkpoint) = receiver.recv().await {
                checkpoints.push(checkpoint);
            }
            checkpoints
        });
        let _ = executor.await;

        Ok(task.await?.into())
    }
}

#[derive(Default)]
pub struct SubscriptionRoot;

#[Subscription]
impl SubscriptionRoot {
    async fn transaction_stream(
        &self,
        start_timestamp_ms: u64,
        end_timestamp_ms: u64,
    ) -> Result<impl Stream<Item = GraphQLTransactionList>> {
        println!(
            "Subscribing to transactions from {} to {}",
            start_timestamp_ms, end_timestamp_ms
        );

        let (executor, mut receiver, exit_sender) =
            fetch_timeframe_transactions_indexer(start_timestamp_ms, end_timestamp_ms).await?;

        // Wrap both the executor and the receiver into a single stream
        let stream = async_stream::stream! {
            // Run the executor in parallel
            let executor_handle = tokio::spawn(async move {
                let _ = executor.await;
                let _ = exit_sender.send(());
            });

            // Yield items from the receiver stream
            while let Some(checkpoint) = receiver.recv().await {
                yield checkpoint; // Convert checkpoint into GraphQLTransactionList
            };

            // Ensure the executor has finished
            let _ = executor_handle.await;
        };

        Ok(stream)
    }
}

pub type AppSchema = Schema<QueryRoot, EmptyMutation, SubscriptionRoot>;

pub fn create_schema() -> AppSchema {
    Schema::build(QueryRoot, EmptyMutation, SubscriptionRoot).finish()
}

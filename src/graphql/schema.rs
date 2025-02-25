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
        let (executor, mut receiver) =
            fetch_timeframe_transactions_indexer::<GraphQLTransactionList>(
                start_timestamp_ms,
                end_timestamp_ms,
            )
            .await?;

        let task = tokio::spawn(async move {
            let mut checkpoints: Vec<GraphQLTransactionList> = vec![];
            while let Some(checkpoint) = receiver.recv().await {
                println!("Received checkpoint: {:?}", checkpoint.transactions.len());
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

        let (executor, mut receiver) =
            fetch_timeframe_transactions_indexer(start_timestamp_ms, end_timestamp_ms).await?;

        let stream = async_stream::stream! {
            let executor_handle = tokio::spawn(async move {
                let _ = executor.await;
            });

            while let Some(checkpoint) = receiver.recv().await {
                yield checkpoint;
            };

            let _ = executor_handle.await;
        };

        Ok(stream)
    }
}

pub type AppSchema = Schema<QueryRoot, EmptyMutation, SubscriptionRoot>;

pub fn create_schema() -> AppSchema {
    Schema::build(QueryRoot, EmptyMutation, SubscriptionRoot).finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_graphql::Request;
    use tokio_stream::StreamExt;

    const TEST_START_TIMESTAMP_MS: u64 = 1704067200000; // Jan 1, 2024, 00:00:00 UTC
    const TEST_END_TIMESTAMP_MS: u64 = 1704067201000; // Jan 1, 2024, 00:00:01 UTC

    #[tokio::test]
    async fn test_snapshot_query() {
        let schema = create_schema();

        let query = format!(
            "{{
                snapshot(startTimestampMs: {}, endTimestampMs: {}) {{
                    transactions {{ timestamp }}
                }}
            }}",
            TEST_START_TIMESTAMP_MS, TEST_END_TIMESTAMP_MS
        );

        let response = schema.execute(Request::new(query)).await;

        assert!(response.is_ok(), "Query execution failed");
        let data = response.data.into_json().unwrap();
        println!("Response data: {:?}", data);

        assert!(
            data["snapshot"]["transactions"].is_array(),
            "Transactions should be an array"
        );
    }

    #[tokio::test]
    async fn test_transaction_stream_subscription() {
        let schema = create_schema();

        let subscription = format!(
            "subscription {{
                transactionStream(startTimestampMs: {}, endTimestampMs: {}) {{
                    transactions {{ timestamp }}
                }}
            }}",
            TEST_START_TIMESTAMP_MS, TEST_END_TIMESTAMP_MS
        );

        let mut stream = schema.execute_stream(Request::new(subscription));

        let mut received_items = 0;
        while let Some(response) = stream.next().await {
            assert!(response.is_ok(), "Stream response failed");
            let data = response.data.into_json().unwrap();
            println!("Stream response data: {:?}", data);

            assert!(
                data["transactionStream"].is_object(),
                "Transaction stream item should be an object"
            );
            received_items += 1;

            if received_items > 5 {
                break;
            }
        }

        assert!(
            received_items > 0,
            "No items received from the subscription"
        );
    }
}

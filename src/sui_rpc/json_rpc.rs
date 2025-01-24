// -------------------------------------------------------------------------------------------------
// -------------------------------------------------------------------------------------------------
// ----   Code used previously to fetch transaction and checkpoint data from the Sui Json RPC   ----
// ----   Maintained for future reference. Currently unused.                                    ----
// -------------------------------------------------------------------------------------------------
// -------------------------------------------------------------------------------------------------
use anyhow::Result;
use futures::{stream, StreamExt};
use sui_sdk::{
    rpc_types::{
        Checkpoint, CheckpointId, SuiTransactionBlockResponse, SuiTransactionBlockResponseOptions,
    },
    types::{digests::TransactionDigest, sui_serde::BigInt},
    SuiClient,
};

use super::utils::{get_checkpoint_bounds, get_sui_client};

const QUERY_MAX_RESULT_LIMIT: usize = 50;

async fn fetch_checkpoint_multiple_limit(
    sui_client: &SuiClient,
    transaction_digests: Vec<TransactionDigest>,
) -> Result<Vec<SuiTransactionBlockResponse>> {
    assert!(
        transaction_digests.len() <= QUERY_MAX_RESULT_LIMIT,
        "Cannot query more than 50 transactions in one RPC call"
    );
    // Fetch the transaction data
    sui_client
        .read_api()
        .multi_get_transactions_with_options(
            transaction_digests,
            SuiTransactionBlockResponseOptions {
                show_object_changes: true,
                ..Default::default()
            },
        )
        .await
        .map_err(|_| anyhow::anyhow!("Transaction not found"))
}

/// Fetches multiple transactions by their transaction digest from the Sui RPC.
/// # Arguments
/// * `transaction_digests` - The transaction digests of each transaction to fetch.
/// * `use_testnet` - A boolean indicating whether to connect to the testnet (true) or mainnet (false).
/// # Returns
/// A `Result` containing a vector of transaction data if successful or an error if the operation fails.
/// If a single transaction fails to fetch, the entire operation will fail.
pub async fn fetch_checkpoint_transaction_multiple(
    transaction_digests: Vec<TransactionDigest>,
) -> Result<Vec<SuiTransactionBlockResponse>> {
    let sui_client = get_sui_client().await?;

    // Chunk the transaction digests into smaller queries so that RPC does not complain
    let transaction_digests_chunks = transaction_digests
        .chunks(QUERY_MAX_RESULT_LIMIT)
        .map(|chunk| chunk.to_vec())
        .collect::<Vec<_>>();

    // Fetch each chunk asynchronously
    let tasks = stream::iter(transaction_digests_chunks)
        .map(|transaction_digests_chunk| {
            fetch_checkpoint_multiple_limit(&sui_client, transaction_digests_chunk)
        })
        .buffer_unordered(10)
        .collect::<Vec<_>>()
        .await;

    // Convert Vec<Result<_>> -> Result<Vec<_>>
    let result = tasks.into_iter().collect::<Result<Vec<_>>>()?;

    // Flatten the results
    Ok(result.into_iter().flatten().collect::<Vec<_>>())
}

/// Fetches transaction data by its transaction digest from the Sui RPC.
/// # Arguments
/// * `transaction_digest` - The transaction digest of the transaction to fetch.
/// * `use_testnet` - A boolean indicating whether to connect to the testnet (true) or mainnet (false).
/// # Returns
/// A `Result` containing the transaction data if successful or an error if the operation fails.
pub async fn fetch_checkpoint_transaction(
    transaction_digest: TransactionDigest,
) -> Result<SuiTransactionBlockResponse> {
    // Determine the network to connect to based on `use_testnet`
    let sui_client = get_sui_client().await?;

    // Fetch the transaction data
    sui_client
        .read_api()
        .get_transaction_with_options(
            transaction_digest,
            SuiTransactionBlockResponseOptions {
                show_object_changes: true,
                ..Default::default()
            },
        )
        .await
        .map_err(|e| anyhow::anyhow!("Transaction not found: {:?}", e))
}

/// Fetches checkpoint data by its sequence number from the Sui RPC.
/// # Arguments
/// * `sequence_number` - The sequence number of the checkpoint to fetch.
/// * `use_testnet` - A boolean indicating whether to connect to the testnet (true) or mainnet (false).
/// # Returns
/// A `Result` containing the checkpoint data if successful or an error if the operation fails.
pub async fn fetch_checkpoint(sequence_number: u64) -> Result<Checkpoint> {
    let sui_client = get_sui_client().await?;

    // Fetch the checkpoint data
    let checkpoint = sui_client
        .read_api()
        .get_checkpoint(CheckpointId::SequenceNumber(sequence_number))
        .await?;

    Ok(checkpoint)
}

/// Fetches a range of checkpoint data within a specified timeframe from the Sui RPC.
/// # Arguments
/// * `start_timestamp_ms` - The start timestamp of the timeframe in milliseconds.
/// * `end_timestamp_ms` - The end timestamp of the timeframe in milliseconds.
/// * `use_testnet` - A boolean indicating whether to connect to the testnet (true) or mainnet (false).
/// # Returns
/// A `Result` containing a vector of checkpoint data within the specified timeframe if successful or an error if the operation fails.
pub async fn fetch_timeframe(
    start_timestamp_ms: u64,
    end_timestamp_ms: u64,
) -> Result<Vec<Checkpoint>> {
    if start_timestamp_ms >= end_timestamp_ms {
        return Err(anyhow::anyhow!(
            "start_timestamp_ms ({}) must be less than end_timestamp_ms ({})",
            start_timestamp_ms,
            end_timestamp_ms
        ));
    }

    let sui_client = get_sui_client().await?;

    let (start_index, end_index) =
        get_checkpoint_bounds(&sui_client, start_timestamp_ms, end_timestamp_ms).await?;

    // Collect checkpoints using pages
    let init_cursor_u64 = start_index;
    let mut checkpoints_page = sui_client
        .read_api()
        .get_checkpoints(Some(BigInt::from(init_cursor_u64)), None, false)
        .await?;

    let mut checkpoints = Vec::new();
    while checkpoints_page.has_next_page {
        for checkpoint in checkpoints_page.data {
            if checkpoint.sequence_number > end_index {
                break;
            }
            if checkpoint.timestamp_ms >= start_timestamp_ms
                && checkpoint.timestamp_ms <= end_timestamp_ms
            {
                checkpoints.push(checkpoint);
            }
        }

        let cursor = checkpoints_page
            .next_cursor
            .ok_or_else(|| anyhow::anyhow!("fetch_timeframe: next_cursor not found"))?;

        if cursor.ge(&end_index) {
            break;
        }
        checkpoints_page = sui_client
            .read_api()
            .get_checkpoints(Some(cursor), None, false)
            .await?;
    }

    Ok(checkpoints)
}

#[cfg(test)]
mod tests {
    use super::*; // Import the function to be tested
    use tokio; // Required for asynchronous tests

    #[tokio::test]
    async fn test_fetch_checkpoint_mainnet() {
        // Define a sequence number to test
        let sequence_number = 1000;

        // Call the function and check for success
        match fetch_checkpoint(sequence_number).await {
            Ok(checkpoint) => {
                // Validate the returned checkpoint
                println!("Mainnet Checkpoint retrieved: {:?}", checkpoint);
                assert!(
                    checkpoint.sequence_number == sequence_number,
                    "Sequence number mismatch"
                );
            }
            Err(err) => {
                panic!("Function failed with error: {}", err);
            }
        }
    }

    #[tokio::test]
    async fn test_fetch_timeframe_mainnet() {
        // Define start and end timestamps for the timeframe
        let start_timestamp_ms = 1737218035000;
        let end_timestamp_ms = 1737218037000;

        // Call the function and check for success
        match fetch_timeframe(start_timestamp_ms, end_timestamp_ms).await {
            Ok(checkpoints) => {
                // Validate the returned checkpoints
                println!(
                    "{:#?}",
                    checkpoints
                        .iter()
                        .map(|checkpoint| checkpoint.timestamp_ms)
                        .collect::<Vec<_>>()
                );
                assert!(!checkpoints.is_empty(), "No checkpoints found");
                assert!(
                    checkpoints.iter().all(|checkpoint| {
                        checkpoint.timestamp_ms >= start_timestamp_ms
                            && checkpoint.timestamp_ms <= end_timestamp_ms
                    }),
                    "Timestamps out of range"
                );
            }
            Err(err) => {
                panic!("Function failed with error: {}", err);
            }
        }
    }
}

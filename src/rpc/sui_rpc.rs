use eyre::Result;
use futures::{stream, StreamExt};
use sui_sdk::{
    rpc_types::{
        Checkpoint, CheckpointId, SuiTransactionBlockResponse, SuiTransactionBlockResponseOptions,
    },
    types::{digests::TransactionDigest, sui_serde::BigInt},
    SuiClient, SuiClientBuilder,
};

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
        .map_err(|e| eyre::eyre!(e))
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
    use_testnet: bool,
) -> Result<Vec<SuiTransactionBlockResponse>> {
    let sui_client = if use_testnet {
        SuiClientBuilder::default().build_testnet().await?
    } else {
        SuiClientBuilder::default().build_mainnet().await?
    };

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
    use_testnet: bool,
) -> Result<SuiTransactionBlockResponse> {
    // Determine the network to connect to based on `use_testnet`
    let sui_client = if use_testnet {
        SuiClientBuilder::default().build_testnet().await?
    } else {
        SuiClientBuilder::default().build_mainnet().await?
    };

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
        .map_err(|_| eyre::eyre!("Transaction not found"))
}

/// Fetches checkpoint data by its sequence number from the Sui RPC.
/// # Arguments
/// * `sequence_number` - The sequence number of the checkpoint to fetch.
/// * `use_testnet` - A boolean indicating whether to connect to the testnet (true) or mainnet (false).
/// # Returns
/// A `Result` containing the checkpoint data if successful or an error if the operation fails.
pub async fn fetch_checkpoint(sequence_number: u64, use_testnet: bool) -> Result<Checkpoint> {
    let sui_client = get_sui_client(use_testnet).await?;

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
    use_testnet: bool,
) -> Result<Vec<Checkpoint>> {
    if start_timestamp_ms >= end_timestamp_ms {
        return Err(eyre::eyre!(
            "start_timestamp_ms ({}) must be less than end_timestamp_ms ({})",
            start_timestamp_ms,
            end_timestamp_ms
        ));
    }

    // Determine the network to connect to based on `use_testnet`
    let sui_client = get_sui_client(use_testnet).await?;

    // Fetch the latest checkpoint sequence number
    let latest_checkpoint = sui_client
        .read_api()
        .get_latest_checkpoint_sequence_number()
        .await?;

    // Find the earliest checkpoint within the timeframe
    let start_index = binary_search_checkpoint(&sui_client, latest_checkpoint, |checkpoint| {
        checkpoint.timestamp_ms >= start_timestamp_ms
    })
    .await;

    // Find the latest checkpoint within the timeframe
    let end_index = binary_search_checkpoint(&sui_client, latest_checkpoint, |checkpoint| {
        checkpoint.timestamp_ms > end_timestamp_ms
    })
    .await
    .map(|index| index.saturating_sub(1));

    // Collect checkpoints using pages
    let init_cursor_u64 = start_index.unwrap_or(0);
    let mut checkpoints_page = sui_client
        .read_api()
        .get_checkpoints(Some(BigInt::from(init_cursor_u64)), None, false)
        .await?;

    let mut checkpoints = Vec::new();
    while checkpoints_page.has_next_page {
        // Add checkpoints untill the end index is reached
        // @TODO: Optimize this to fetch only the required checkpoints. This might be slow for large timeframes.
        for checkpoint in checkpoints_page.data {
            if end_index.is_some() && checkpoint.sequence_number > end_index.unwrap() {
                break;
            }
            checkpoints.push(checkpoint);
        }

        let cursor = checkpoints_page.next_cursor.unwrap();

        if end_index.is_some() && cursor.ge(&end_index.unwrap()) {
            break;
        }
        checkpoints_page = sui_client
            .read_api()
            .get_checkpoints(Some(cursor), None, false)
            .await?;
    }

    Ok(checkpoints)
}

// Helper function to create a SuiClient based on the network type
async fn get_sui_client(use_testnet: bool) -> Result<SuiClient> {
    let sui_client = if use_testnet {
        SuiClientBuilder::default().build_testnet().await?
    } else {
        SuiClientBuilder::default().build_mainnet().await?
    };

    Ok(sui_client)
}

// Helper function to perform binary search on checkpoints
async fn binary_search_checkpoint<F>(
    sui_client: &SuiClient,
    latest_checkpoint: u64,
    condition: F,
) -> Option<u64>
where
    F: Fn(&Checkpoint) -> bool,
{
    let mut low = 0;
    let mut high = latest_checkpoint;
    let mut result = None;

    while low <= high {
        let mid = (low + high) / 2;
        let checkpoint = sui_client
            .read_api()
            .get_checkpoint(CheckpointId::SequenceNumber(mid))
            .await
            .ok()?;

        if condition(&checkpoint) {
            result = Some(mid);
            if mid == 0 {
                break;
            }
            high = mid - 1;
        } else {
            if mid == latest_checkpoint {
                break;
            }
            low = mid + 1;
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*; // Import the function to be tested
    use tokio; // Required for asynchronous tests

    #[tokio::test]
    async fn test_fetch_checkpoint_mainnet() {
        // Define a sequence number to test
        let sequence_number = 1000;

        // Use mainnet for testing
        let use_testnet = false;

        // Call the function and check for success
        match fetch_checkpoint(sequence_number, use_testnet).await {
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
    async fn test_fetch_timeframe_testnet() {
        // Define start and end timestamps for the timeframe
        let start_timestamp_ms = 1736900000000;
        let end_timestamp_ms = 1736901000000;

        // Use testnet for testing
        let use_testnet = true;

        // Call the function and check for success
        match fetch_timeframe(start_timestamp_ms, end_timestamp_ms, use_testnet).await {
            Ok(checkpoints) => {
                // Validate the returned checkpoints
                println!("Testnet Checkpoints retrieved: {:?}", checkpoints);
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

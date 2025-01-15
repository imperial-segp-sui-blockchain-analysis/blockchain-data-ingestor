use eyre::Result;
use sui_sdk::{
    rpc_types::{
        Checkpoint, CheckpointId, SuiTransactionBlockResponse, SuiTransactionBlockResponseOptions,
    },
    types::digests::TransactionDigest,
    SuiClientBuilder,
};

use tokio_stream::StreamExt;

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
    tokio_stream::iter(transaction_digests)
        .then(|digest| async move { fetch_checkpoint_transaction(digest, use_testnet).await })
        .collect::<Result<Vec<_>>>()
        .await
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
    // Determine the network to connect to based on `use_testnet`
    let sui_client = if use_testnet {
        SuiClientBuilder::default().build_testnet().await?
    } else {
        SuiClientBuilder::default().build_mainnet().await?
    };

    // Fetch the checkpoint data
    let checkpoint = sui_client
        .read_api()
        .get_checkpoint(CheckpointId::SequenceNumber(sequence_number))
        .await?;

    Ok(checkpoint)
}

#[cfg(test)]
mod tests {
    use super::*; // Import the function to be tested
    use tokio; // Required for asynchronous tests

    #[tokio::test]
    async fn test_fetch_checkpoint_testnet() {
        // Define a sequence number to test
        let sequence_number = 1000;

        // Use testnet for testing
        let use_testnet = true;

        // Call the function and check for success
        match fetch_checkpoint(sequence_number, use_testnet).await {
            Ok(checkpoint) => {
                // Validate the returned checkpoint
                println!("Testnet Checkpoint retrieved: {:?}", checkpoint);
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
}

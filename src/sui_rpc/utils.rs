use std::{future::Future, time::Duration};

use anyhow::Result;
use sui_sdk::{
    rpc_types::{Checkpoint, CheckpointId},
    SuiClient, SuiClientBuilder,
};

const MAX_RETRIES: usize = 5;
const INITIAL_DELAY: Duration = Duration::from_secs(1);
const MAX_DELAY: Duration = Duration::from_secs(16);

// Helper function to create a SuiClient
pub async fn get_sui_client() -> Result<SuiClient> {
    let sui_client = SuiClientBuilder::default().build_mainnet().await?;
    Ok(sui_client)
}

pub async fn get_checkpoint_bounds(
    sui_client: &SuiClient,
    start_timestamp_ms: u64,
    end_timestamp_ms: u64,
) -> Result<(u64, u64)> {
    // Fetch the latest checkpoint sequence number
    let latest_checkpoint = sui_client
        .read_api()
        .get_latest_checkpoint_sequence_number()
        .await?;

    // Find the earliest checkpoint within the timeframe
    let start_index = binary_search_checkpoint(sui_client, latest_checkpoint, |checkpoint| {
        checkpoint.timestamp_ms >= start_timestamp_ms
    })
    .await
    .ok_or_else(|| anyhow::anyhow!("SUI UTILS: get_checkpoint_bounds failed"))?;

    // Find the latest checkpoint within the timeframe
    let end_index = binary_search_checkpoint(sui_client, latest_checkpoint, |checkpoint| {
        checkpoint.timestamp_ms > end_timestamp_ms
    })
    .await
    .ok_or_else(|| anyhow::anyhow!("SUI UTILS: get_checkpoint_bounds failed"))?;

    Ok((start_index, end_index))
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

        let checkpoint = get_checkpoint_with_retry(sui_client, CheckpointId::SequenceNumber(mid))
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

pub async fn get_checkpoint_with_retry(
    sui_client: &SuiClient,
    checkpoint_id: CheckpointId,
) -> Result<Checkpoint> {
    retry_with_backoff(
        MAX_RETRIES,   // Maximum number of attempts
        INITIAL_DELAY, // Initial delay between retries
        MAX_DELAY,     // Maximum delay between retries
        || async {
            sui_client
                .read_api()
                .get_checkpoint(checkpoint_id)
                .await
                .map_err(|e| anyhow::anyhow!("Failed to fetch checkpoint: {:?}", e))
        },
    )
    .await
}

// A helper function to perform exponential backoff retries
pub async fn retry_with_backoff<F, Fut, T>(
    max_attempts: usize,
    initial_delay: Duration,
    max_delay: Duration,
    mut operation: F,
) -> Result<T>
where
    F: FnMut() -> Fut + Send,
    Fut: Future<Output = Result<T>> + Send,
{
    let mut attempts = 0;
    let mut delay = initial_delay;

    loop {
        attempts += 1;

        match operation().await {
            Ok(result) => return Ok(result),
            Err(e) if attempts < max_attempts => {
                eprintln!(
                    "Attempt {} failed: {}. Retrying in {:?}...",
                    attempts, e, delay
                );
                tokio::time::sleep(delay).await;
                delay = std::cmp::min(delay * 2, max_delay); // Exponential backoff
            }
            Err(e) => {
                eprintln!("All {} attempts failed: {}", attempts, e);
                return Err(e);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::{Arc, Mutex};

    struct MockOperation {
        pub attempts: Arc<Mutex<usize>>,
    }

    impl MockOperation {
        fn new() -> Self {
            Self {
                attempts: Arc::new(Mutex::new(0)),
            }
        }

        async fn successful_operation(&self) -> Result<()> {
            let mut attempts = self.attempts.lock().unwrap();
            *attempts += 1;
            Ok(())
        }

        async fn failing_operation(&self) -> Result<()> {
            let mut attempts = self.attempts.lock().unwrap();
            *attempts += 1;
            Err(anyhow::anyhow!("Operation failed"))
        }

        async fn eventually_successful_operation(&self) -> Result<()> {
            let mut attempts = self.attempts.lock().unwrap();
            *attempts += 1;
            if *attempts < 3 {
                Err(anyhow::anyhow!("Operation failed"))
            } else {
                Ok(())
            }
        }
    }

    #[tokio::test]
    async fn test_retry_backoff_successful() {
        let operation = MockOperation::new();
        let result = retry_with_backoff(5, Duration::from_secs(1), Duration::from_secs(16), || {
            operation.successful_operation()
        })
        .await;

        assert!(result.is_ok());
        assert_eq!(*operation.attempts.lock().unwrap(), 1);
    }

    #[tokio::test]
    async fn test_retry_backoff_failing() {
        let operation = MockOperation::new();
        let result = retry_with_backoff(5, Duration::from_secs(1), Duration::from_secs(16), || {
            operation.failing_operation()
        })
        .await;

        assert!(result.is_err());
        assert_eq!(*operation.attempts.lock().unwrap(), 5);
    }

    #[tokio::test]
    async fn test_retry_backoff_eventually_successful() {
        let operation = MockOperation::new();
        let result = retry_with_backoff(5, Duration::from_secs(1), Duration::from_secs(16), || {
            operation.eventually_successful_operation()
        })
        .await;

        assert!(result.is_ok());
        assert_eq!(*operation.attempts.lock().unwrap(), 3);
    }
}

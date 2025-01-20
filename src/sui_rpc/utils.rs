use anyhow::Result;
use sui_sdk::{
    rpc_types::{Checkpoint, CheckpointId},
    SuiClient, SuiClientBuilder,
};

#[allow(dead_code)]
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

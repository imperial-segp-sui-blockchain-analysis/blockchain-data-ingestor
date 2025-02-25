use std::{collections::HashMap, path::PathBuf};

use anyhow::Result;
use async_trait::async_trait;
use prometheus::Registry;
use sui_data_ingestion_core::{
    DataIngestionMetrics, IndexerExecutor, ReaderOptions, ShimProgressStore, Worker, WorkerPool,
};
use sui_types::{
    full_checkpoint_content::CheckpointData, messages_checkpoint::CheckpointSequenceNumber,
};

use futures::Future;
use tokio::sync::{
    mpsc::{self, Receiver, Sender},
    oneshot,
};

const CHANNEL_SIZE: usize = 1000;
const NUM_THREADS: usize = 10;
const REMOTE_URL: &str = "https://storage.googleapis.com/mysten-mainnet-checkpoints";
const CACHE_DIR: &str = "/tmp/checkpoints/";
const BATCH_SIZE: usize = 64;

use super::utils::{get_checkpoint_bounds, get_sui_client};

// -------------------------------------------------------------------------------------------------
// Initiall implementation copied from:
// https://github.com/gdanezis/sui-harvest/blob/ab42e81cd9d39bad5d5c73b6c6a424d8d11fa969/src/lib.rs

pub struct EventExtractWorker<T>
where
    T: From<CheckpointData>,
{
    sender: Sender<(u64, T)>,
}

impl<T> EventExtractWorker<T>
where
    T: From<CheckpointData> + Send + Sync + 'static,
{
    pub async fn initialize(
        initial: u64,
        limit: u64,
        remote_store_url: String,
        concurrency: usize,
        cache_folder: Option<PathBuf>,
    ) -> Result<(
        impl Future<Output = Result<HashMap<String, CheckpointSequenceNumber>>>,
        Receiver<T>,
    )> {
        let (sender_worker, mut receiver_worker) = mpsc::channel::<(u64, T)>(CHANNEL_SIZE);
        let (sender_out, recevier_out) = mpsc::channel::<T>(CHANNEL_SIZE);
        let (exit_sender, exit_receiver) = oneshot::channel();

        // Monitor checkpoint throughput and exit once we reach our target
        tokio::spawn(async move {
            let mut data = HashMap::new();
            let mut next_wait_for = initial;
            loop {
                if let Some((sequence, checkpoint)) = receiver_worker.recv().await {
                    data.insert(sequence, checkpoint);

                    while data.contains_key(&next_wait_for) {
                        let data_item = data.remove(&next_wait_for).unwrap();
                        let Ok(_) = sender_out.send(data_item).await else {
                            return;
                        };
                        next_wait_for += 1;

                        // Exit automatically if we reach the end
                        if next_wait_for >= limit {
                            println!("Reached limit: {}", limit);
                            exit_sender.send(()).unwrap();
                            return;
                        }
                    }
                }
            }
        });

        let worker = Self {
            sender: sender_worker,
        };

        // Also make a custom executor
        let metrics = DataIngestionMetrics::new(&Registry::new());
        let progress_store = ShimProgressStore(initial);
        let mut executor = IndexerExecutor::new(progress_store, 1, metrics);
        let worker_pool = WorkerPool::new(worker, "workflow".to_string(), concurrency);
        executor.register(worker_pool).await?;

        let folder = cache_folder.unwrap_or_else(|| tempfile::tempdir().unwrap().into_path());

        let join = executor.run(
            folder,
            Some(remote_store_url),
            vec![],
            ReaderOptions {
                batch_size: BATCH_SIZE,
                gc_checkpoint_files: false,
                upper_limit: Some(limit + BATCH_SIZE as u64),
                ..Default::default()
            },
            exit_receiver,
        );

        Ok((join, recevier_out))
    }
}

#[async_trait]
impl<T> Worker for EventExtractWorker<T>
where
    T: From<CheckpointData> + Send + Sync + 'static,
{
    type Result = ();
    async fn process_checkpoint<'b, 'c>(&'b self, checkpoint: &'c CheckpointData) -> Result<()> {
        let sequence = checkpoint.checkpoint_summary.sequence_number;
        // Push transactions to aggregator
        self.sender
            .send((sequence, checkpoint.clone().into()))
            .await?;
        Ok(())
    }
}
// -------------------------------------------------------------------------------------------------
pub async fn fetch_timeframe_transactions_indexer<
    T: From<CheckpointData> + Send + Sync + 'static,
>(
    start_timestamp_ms: u64,
    end_timestamp_ms: u64,
) -> Result<(
    impl Future<Output = Result<HashMap<String, CheckpointSequenceNumber>>>,
    Receiver<T>,
)> {
    if end_timestamp_ms < start_timestamp_ms {
        return Err(anyhow::anyhow!(
            "Starting timestamp must be less than or equal to end timestamp"
        ));
    }

    let sui_client = get_sui_client().await?;
    let (start_idx, end_idx) =
        get_checkpoint_bounds(&sui_client, start_timestamp_ms, end_timestamp_ms).await?;

    println!("Fetched start_idx: {} and end_idx: {}", start_idx, end_idx);

    if end_idx < start_idx {
        return Err(anyhow::anyhow!(
            "No transactions found in the given timeframe"
        ));
    }
    let (executor, receiver) = EventExtractWorker::initialize(
        start_idx,
        end_idx,
        REMOTE_URL.to_string(),
        NUM_THREADS,
        Some(PathBuf::from(CACHE_DIR.to_string())),
    )
    .await?;

    Ok((executor, receiver))
}
#[cfg(test)]
mod tests {
    use crate::graphql::types::transaction_list::GraphQLTransactionList;

    use super::*;

    type T = GraphQLTransactionList;

    #[tokio::test]
    async fn test_event_extract_worker_initialize() {
        let (executor, receiver) =
            EventExtractWorker::<T>::initialize(0, 10, REMOTE_URL.to_string(), NUM_THREADS, None)
                .await
                .unwrap();

        assert!(receiver.is_empty());

        let _ = executor.await;
    }

    #[tokio::test]
    async fn test_fetch_timeframe_transactions_indexer() {
        const START: u64 = 1737373456000;
        const END: u64 = 1737373506000;

        let (executor, mut receiver) = fetch_timeframe_transactions_indexer::<T>(START, END)
            .await
            .unwrap();

        let _ = executor.await;

        // Check if we have received any transactions
        assert!(!receiver.is_empty());
        while let Some(chk) = receiver.recv().await {
            // Ensure that each timestamp is in the correct range
            assert!(chk
                .transactions
                .iter()
                .all(|tx| { tx.timestamp >= START && tx.timestamp <= END }));
        }
    }

    #[tokio::test]
    async fn test_invalid_timestamps() {
        let result = fetch_timeframe_transactions_indexer::<T>(100, 0);

        assert!(result.await.is_err());
    }

    #[tokio::test]
    async fn test_empty_timeframe() {
        let result = fetch_timeframe_transactions_indexer::<T>(1737373456060, 1737373456120).await;

        assert!(result.is_err());
        assert!(result
            .err()
            .unwrap()
            .to_string()
            .contains("No transactions found in the given timeframe"));

        let result = fetch_timeframe_transactions_indexer::<T>(1737373456120, 1737373456200).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_edge_bound() {
        let result = fetch_timeframe_transactions_indexer::<T>(1737373456198, 1737373456200).await;

        assert!(result.is_ok());

        let result = fetch_timeframe_transactions_indexer::<T>(1737373456199, 1737373456199).await;
        assert!(result.is_ok());
    }
}

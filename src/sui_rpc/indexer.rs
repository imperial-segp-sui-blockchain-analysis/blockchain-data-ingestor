use std::{collections::HashMap, path::PathBuf};

use anyhow::Result;
use async_trait::async_trait;
use prometheus::Registry;
use sui_data_ingestion_core::{
    DataIngestionMetrics, IndexerExecutor, ProgressStore, ReaderOptions, Worker, WorkerPool,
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
const BATCH_SIZE: usize = 100;

use super::utils::{get_checkpoint_bounds, get_sui_client};

// -------------------------------------------------------------------------------------------------
// Initiall implementation copied from:
// https://github.com/gdanezis/sui-harvest/blob/ab42e81cd9d39bad5d5c73b6c6a424d8d11fa969/src/lib.rs
pub struct ShimProgressStore(pub u64);

#[async_trait]
impl ProgressStore for ShimProgressStore {
    async fn load(&mut self, _: String) -> Result<CheckpointSequenceNumber> {
        Ok(self.0)
    }
    async fn save(&mut self, _: String, _: CheckpointSequenceNumber) -> Result<()> {
        Ok(())
    }
}

pub struct EventExtractWorker<T>
where
    T: From<CheckpointData>,
{
    sender: Sender<T>,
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
        oneshot::Sender<()>,
    )> {
        let (sender, receiver) = mpsc::channel::<T>(CHANNEL_SIZE);
        let (exit_sender, exit_receiver) = oneshot::channel();

        let worker = Self { sender };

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
                upper_limit: Some(limit),
                batch_size: BATCH_SIZE,
                gc_checkpoint_files: false,
                ..Default::default()
            },
            exit_receiver,
        );

        Ok((join, receiver, exit_sender))
    }
}

#[async_trait]
impl<T> Worker for EventExtractWorker<T>
where
    T: From<CheckpointData> + Send + Sync + 'static,
{
    type Result = ();
    async fn process_checkpoint<'b, 'c>(&'b self, checkpoint: &'c CheckpointData) -> Result<()> {
        // Push transactions to aggregator
        self.sender.send(checkpoint.clone().into()).await?;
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
    oneshot::Sender<()>,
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

    let (executor, receiver, exit_sender) = EventExtractWorker::initialize(
        start_idx,
        end_idx,
        REMOTE_URL.to_string(),
        NUM_THREADS,
        Some(PathBuf::from(CACHE_DIR.to_string())),
    )
    .await?;

    Ok((executor, receiver, exit_sender))
}
#[cfg(test)]
mod tests {
    use crate::graphql::types::transaction_list::GraphQLTransactionList;

    use super::*;

    type T = GraphQLTransactionList;

    #[tokio::test]
    async fn test_event_extract_worker_initialize() {
        let (executor, receiver, exit_sender) =
            EventExtractWorker::<T>::initialize(0, 10, REMOTE_URL.to_string(), NUM_THREADS, None)
                .await
                .unwrap();

        // Ensure the receiver is empty initially
        assert!(receiver.is_empty());

        // Send the exit signal
        exit_sender.send(()).unwrap();
        let _ = executor.await;
    }

    #[tokio::test]
    async fn test_fetch_timeframe_transactions_indexer() {
        const START: u64 = 1737373456000;
        const END: u64 = 1737373506000;

        let (executor, receiver, exit_sender) =
            fetch_timeframe_transactions_indexer::<T>(START, END)
                .await
                .unwrap();

        // Ensure the receiver is empty initially
        assert!(receiver.is_empty());

        // Send the exit signal
        exit_sender.send(()).unwrap();

        let _ = executor.await;
    }

    #[tokio::test]
    async fn test_invalid_timestamps() {
        // Assert that result is an error
        let result = fetch_timeframe_transactions_indexer::<T>(100, 0);

        assert!(result.await.is_err());
    }
}

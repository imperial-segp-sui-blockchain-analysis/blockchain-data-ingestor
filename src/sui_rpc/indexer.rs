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
const NUM_THREADS: usize = 5;
const REMOTE_URL: &str = "https://storage.googleapis.com/mysten-mainnet-checkpoints";
const CACHE_DIR: &str = "./.chk";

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

pub struct EventExtractWorker {
    sender: Sender<CheckpointData>,
}

impl EventExtractWorker {
    pub async fn initialize(
        initial: u64,
        limit: u64,
        remote_store_url: String,
        concurrency: usize,
        cache_folder: Option<PathBuf>,
    ) -> Result<(
        impl Future<Output = Result<HashMap<String, CheckpointSequenceNumber>>>,
        Receiver<CheckpointData>,
        oneshot::Sender<()>,
    )> {
        assert!(
            limit >= initial,
            "EventExtractWorker: Limits bounds are incorrect"
        );

        let (sender, receiver) = mpsc::channel::<CheckpointData>(CHANNEL_SIZE);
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
                ..Default::default()
            },
            exit_receiver,
        );

        Ok((join, receiver, exit_sender))
    }
}

#[async_trait]
impl Worker for EventExtractWorker {
    type Result = ();
    async fn process_checkpoint<'b, 'c>(&'b self, checkpoint: &'c CheckpointData) -> Result<()> {
        // Push transactions to aggregator
        self.sender.send(checkpoint.clone()).await?;
        Ok(())
    }
}
// -------------------------------------------------------------------------------------------------
pub async fn fetch_timeframe_transactions_indexer(
    start_timestamp_ms: u64,
    end_timestamp_ms: u64,
) -> Result<(
    impl Future<Output = Result<HashMap<String, CheckpointSequenceNumber>>>,
    Receiver<CheckpointData>,
    oneshot::Sender<()>,
)> {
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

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
    mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender},
    oneshot,
};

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
    sender: UnboundedSender<CheckpointData>,
}

impl EventExtractWorker {
    pub async fn initialize(
        initial: u64,
        length: u64,
        remote_store_url: String,
        concurrency: usize,
        reader_options: Option<ReaderOptions>,
        cache_folder: Option<PathBuf>,
    ) -> Result<(
        impl Future<Output = Result<HashMap<String, CheckpointSequenceNumber>>>,
        UnboundedReceiver<CheckpointData>,
    )> {
        let (sender, mut receiver) = unbounded_channel::<CheckpointData>();
        let (sender_out, receiver_out) = unbounded_channel::<CheckpointData>();
        let (exit_sender, exit_receiver) = oneshot::channel();

        // Monitor checkpoint throughput and exit once we reach our target
        tokio::spawn(async move {
            let mut data = HashMap::new();
            let mut next_wait_for = initial;
            loop {
                if let Some(checkpoint) = receiver.recv().await {
                    data.insert(checkpoint.checkpoint_summary.sequence_number, checkpoint);

                    while data.contains_key(&next_wait_for) {
                        let data_item = data.remove(&next_wait_for).unwrap();
                        let Ok(_) = sender_out.send(data_item) else {
                            return;
                        };
                        next_wait_for += 1;

                        // Exit automatically if we reach the end
                        if next_wait_for == initial + length {
                            exit_sender.send(()).unwrap();
                            return;
                        }
                    }
                }
            }
        });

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
            reader_options.unwrap_or_default(),
            exit_receiver,
        );

        Ok((join, receiver_out))
    }
}

#[async_trait]
impl Worker for EventExtractWorker {
    type Result = ();
    async fn process_checkpoint<'a, 'b>(&'a self, checkpoint: &'b CheckpointData) -> Result<()> {
        // Push transactions to aggregator
        self.sender.send(checkpoint.clone())?;
        Ok(())
    }
}
// -------------------------------------------------------------------------------------------------
pub async fn fetch_timeframe_transactions_indexer(
    start_timestamp_ms: u64,
    end_timestamp_ms: u64,
) -> Result<(
    impl Future<Output = Result<HashMap<String, CheckpointSequenceNumber>>>,
    UnboundedReceiver<CheckpointData>,
)> {
    let sui_client = get_sui_client().await.unwrap(); // TODO: Error handling
    let (start_idx, end_idx) =
        get_checkpoint_bounds(&sui_client, start_timestamp_ms, end_timestamp_ms)
            .await
            .unwrap(); // TODO: Error handling

    println!("Fetched start_idx: {} and end_idx: {}", start_idx, end_idx);
    let (executor, receiver) = EventExtractWorker::initialize(
        start_idx,
        end_idx - start_idx,
        "https://storage.googleapis.com/mysten-mainnet-checkpoints".to_string(), // TODO: Magic numbers
        10, // TODO: Magic numbers
        None,
        None,
    )
    .await?;

    Ok((executor, receiver))
}

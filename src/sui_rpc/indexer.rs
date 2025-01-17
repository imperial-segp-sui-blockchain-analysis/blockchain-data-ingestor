use eyre::Result;
use async_trait::async_trait;
use sui_data_ingestion_core::{setup_single_workflow, Worker};
use sui_types::full_checkpoint_content::CheckpointData;

// Initiall implementation copied from:
// https://github.com/gdanezis/sui-harvest/blob/ab42e81cd9d39bad5d5c73b6c6a424d8d11fa969/src/lib.rs
struct EventExtractWorker<F>
where
    F: Fn(&EventRecord) -> bool,
{
    filter: F,
    sender: UnboundedSender<(CertifiedCheckpointSummary, Vec<EventRecord>)>,
}

impl<F> EventExtractWorker<F>
where
    F: Fn(&EventRecord) -> bool + Send + Sync + 'static,
{
    pub async fn new(
        initial: u64,
        length: u64,
        filter: F,
        remote_store_url: String,
        concurrency: usize,
        reader_options: Option<ReaderOptions>,
        cache_folder: Option<PathBuf>,
    ) -> Result<(
        impl Future<Output = Result<HashMap<String, CheckpointSequenceNumber>>>,
        UnboundedReceiver<(CertifiedCheckpointSummary, Vec<EventRecord>)>,
    )> {
        let (sender, mut receiver) =
            unbounded_channel::<(CertifiedCheckpointSummary, Vec<EventRecord>)>();
        let (sender_out, receiver_out) =
            unbounded_channel::<(CertifiedCheckpointSummary, Vec<EventRecord>)>();
        let (exit_sender, exit_receiver) = oneshot::channel();

        tokio::spawn(async move {
            let mut data = HashMap::new();
            let mut next_wait_for = initial;
            loop {
                if let Some((checkpoint_summary, item)) = receiver.recv().await {
                    data.insert(
                        checkpoint_summary.sequence_number,
                        (checkpoint_summary, item),
                    );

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

        let worker = Self { filter, sender };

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
impl<F> Worker for EventExtractWorker<F>
where
    F: Fn(&EventRecord) -> bool + Send + Sync,
{
    async fn process_checkpoint(&self, checkpoint: CheckpointData) -> Result<()> {
        let timestamp = checkpoint.checkpoint_summary.timestamp_ms;

        // Deconstruct checkpoint data
        let CheckpointData {
            checkpoint_summary,
            checkpoint_contents: _, // We don't need this
            transactions,
        } = checkpoint;

        // Extract all events from the checkpoint
        let mut events = vec![];
        transactions
            .into_iter()
            .enumerate()
            .for_each(|(tx_seq, tx)| {
                if tx.events.is_none() {
                    return;
                }
                tx.events
                    .unwrap()
                    .data
                    .into_iter()
                    .enumerate()
                    .for_each(|(event_seq, event)| {
                        // Define the event record
                        let record = (
                            EventIndex::new(
                                checkpoint_summary.sequence_number,
                                tx_seq as u64,
                                timestamp,
                            ),
                            EventID {
                                tx_digest: *tx.transaction.digest(),
                                event_seq: event_seq as u64,
                            },
                            event,
                        );

                        // Filter the events
                        if (self.filter)(&record) {
                            events.push(record);
                        }
                    });
            });

        // Send them to the aggregator
        self.sender.send((checkpoint_summary, events))?;

        Ok(())
    }
}

pub async fn fetch_timeframe_transactions_indexer(
        start_timestamp_ms: u64,
        end_timestamp_ms: u64,
) -> Result<(
    impl Future<Output = Result<HashMap<String, CheckpointSequenceNumber>>>,
    UnboundedReceiver<(CertifiedCheckpointSummary, Vec<EventRecord>)>,
)> {
        let sui_client = get_sui_client().await?;
        let (start_idx, end_idx) = get_checkpoint_bounds(sui_client, start_timestamp_ms, end_timestamp_ms).await?;

		let (executor, mut receiver) = EventExtractWorker::new(
				SuiIndexerWorker,
				end_idx - start_idx,
                |_| true, // Identity filter
                "https://storage.googleapis.com/mysten-testnet-checkpoints".to_string(),
                1, // TODO: Magic numbers
                None,
                None,
		)
		.await?;
		
		Ok((executor, receiver))
}
use async_graphql::SimpleObject;
use sui_types::messages_checkpoint::CertifiedCheckpointSummary;

// Gas report for a transaction
#[derive(SimpleObject)]
pub struct GasReport {
    pub rolling_computation_cost: u64,
    pub rolling_storage_cost: u64,
    pub rolling_storage_rebate: u64,
}

impl From<CertifiedCheckpointSummary> for GasReport {
    fn from(summary: CertifiedCheckpointSummary) -> Self {
        let gas_summary = summary.epoch_rolling_gas_cost_summary.clone();
        GasReport {
            rolling_computation_cost: gas_summary.computation_cost,
            rolling_storage_cost: gas_summary.storage_cost,
            rolling_storage_rebate: gas_summary.storage_rebate,
        }
    }
}

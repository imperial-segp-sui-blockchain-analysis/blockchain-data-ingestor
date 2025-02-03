use async_graphql::SimpleObject;
use sui_types::full_checkpoint_content::CheckpointData;

use super::transaction::GraphQLSuiTransaction;

/// GraphQL representation of a list of Sui Transactions (Sui checkpoint).
#[derive(SimpleObject)]
pub struct GraphQLTransactionList {
    pub transactions: Vec<GraphQLSuiTransaction>,
}

impl From<Vec<GraphQLTransactionList>> for GraphQLTransactionList {
    fn from(pts: Vec<GraphQLTransactionList>) -> Self {
        GraphQLTransactionList {
            transactions: pts.into_iter().flat_map(|pt| pt.transactions).collect(),
        }
    }
}

impl From<Vec<CheckpointData>> for GraphQLTransactionList {
    fn from(pts: Vec<CheckpointData>) -> Self {
        GraphQLTransactionList {
            transactions: pts
                .into_iter()
                .flat_map(|pt| {
                    pt.transactions
                        .into_iter()
                        .map(move |tx| (pt.checkpoint_summary.clone(), tx).into())
                })
                .collect(),
        }
    }
}

impl From<CheckpointData> for GraphQLTransactionList {
    fn from(pt: CheckpointData) -> Self {
        GraphQLTransactionList {
            transactions: pt
                .transactions
                .into_iter()
                .map(move |tx| (pt.checkpoint_summary.clone(), tx).into())
                .collect(),
        }
    }
}

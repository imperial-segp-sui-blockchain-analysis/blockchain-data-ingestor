use async_graphql::SimpleObject;
use sui_types::{effects::TransactionEffectsAPI, full_checkpoint_content::CheckpointTransaction};

use super::primitives::GraphQLAddress;

#[derive(SimpleObject)]
pub struct GraphQLSuiObjects {
    pub new_objects: Vec<GraphQLAddress>,
    pub unwrapped_objects: Vec<GraphQLAddress>,
    // Objects which have been mutated but not deleted or created
    pub mutated_objects: Vec<GraphQLAddress>,
    // Objects which have been deleted, and can not be recovered
    pub deleted_objects: Vec<GraphQLAddress>,
    // Wrapped objects are similair to deleted objects in that they can not be directly accessed
    // However, they can later be unwrapped and recovered
    pub wrapped_objects: Vec<GraphQLAddress>,
}

impl From<CheckpointTransaction> for GraphQLSuiObjects {
    fn from(transaction: CheckpointTransaction) -> Self {
        let mutated_objects = transaction
            .clone()
            .changed_objects()
            .filter_map(|(obj, new)| new.map(|_| obj.id().into()))
            .collect::<Vec<_>>();

        let new_objects = transaction
            .created_objects()
            .map(|obj| obj.id().into())
            .collect::<Vec<_>>();

        let unwrapped_objects = transaction
            .effects
            .unwrapped()
            .into_iter()
            .map(|((obj, _, _), _)| obj.into())
            .collect::<Vec<_>>();

        let deleted_objects = transaction
            .effects
            .deleted()
            .into_iter()
            .chain(transaction.effects.unwrapped_then_deleted())
            .map(|(obj, _, _)| obj.into())
            .collect::<Vec<_>>();

        let wrapped_objects = transaction
            .effects
            .wrapped()
            .into_iter()
            .map(|(obj, _, _)| obj.into())
            .collect::<Vec<_>>();

        Self {
            new_objects,
            unwrapped_objects,
            mutated_objects,
            deleted_objects,
            wrapped_objects,
        }
    }
}

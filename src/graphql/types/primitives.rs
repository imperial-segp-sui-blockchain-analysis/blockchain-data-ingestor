use async_graphql::SimpleObject;
use sui_sdk::types::base_types::{ObjectID, SuiAddress};

#[derive(SimpleObject)]
pub struct GraphQLAddress {
    pub address: String,
}

impl From<SuiAddress> for GraphQLAddress {
    fn from(value: SuiAddress) -> Self {
        GraphQLAddress {
            address: value.to_string(),
        }
    }
}

impl From<ObjectID> for GraphQLAddress {
    fn from(value: ObjectID) -> Self {
        GraphQLAddress {
            address: value.to_string(),
        }
    }
}

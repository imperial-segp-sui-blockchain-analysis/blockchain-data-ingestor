use async_graphql::{EmptyMutation, EmptySubscription, Object, Schema};

/// Root object for GraphQL queries.
/// This struct defines all the queries that can be made to the API.
#[derive(Default)]
pub struct QueryRoot;

#[Object]
impl QueryRoot {
    /// A sample query to test the GraphQL API.
    /// Returns a static greeting message.
    async fn hello(&self) -> &str {
        "Hello, SUI Blockchain!"
    }

    /// Placeholder function for querying SUI account balance.
    /// Currently, this function sends a request to a dummy endpoint.
    async fn sui_account_balance(&self, account: String) -> String {
        println!("Querying balance for account: {}", account);
        format!("Placeholder balance for account: {}", account)
    }
}

pub type AppSchema = Schema<QueryRoot, EmptyMutation, EmptySubscription>;

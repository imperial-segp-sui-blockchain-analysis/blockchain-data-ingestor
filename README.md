# Blockchain Data Ingestor

This project is a web service written in Rust that exposes a GraphQL API for querying data from the SUI blockchain. It uses `async-graphql` and `actix-web` for the web server and GraphQL integration, with a placeholder setup for future enhancements.

## Features

- **GraphQL API**: Provides a GraphQL endpoint to query data.
- **Docker Support**: Includes a `Dockerfile` to containerize the service.
- **SUI Integration**: Placeholder functions for interacting with the SUI blockchain.
- **Extensible**: Easily add more queries and functionality as needed.

## Getting Started

### Prerequisites

- Rust (latest stable version)
- Docker (optional, for containerization)
- Cargo (Rust's package manager)

### Installation

Currently, one of the dependencies of the ingestor requires rocksdb which can take a very long time to install. Instead, we recommend building a local binary of rocksdb and linking it during compile time:
```bash
git clone https://github.com/facebook/rocksdb && cd rocksdb
git checkout v8.10.0
# Install codec deps first:
sudo apt-get install -y libsnappy-dev zlib1g-dev libbz2-dev liblz4-dev libzstd-dev
# Build shared lib
make -j$(nproc) shared_lib
sudo make install     # installs to /usr/local/lib and headers to /usr/local/include
sudo ldconfig
```

1. Clone the repository:
   ```bash
   git clone <repository-url>
   cd blockchain-data-ingestor
   ```

2. Build the project:
   ```bash
   cargo build
   ```

3. Run the project:
   ```bash
   cargo run
   ```

4. Visit the GraphQL endpoint at: [http://localhost:8000/graphql](http://localhost:8000/graphql)

### Using Docker

#### Build (Option 1)
1. Build the Docker image:
   ```bash
   docker build -t blockchain_data_ingestor .
   ```

2. Run the Docker container:
   ```bash
   docker run -p 8000:8000 blockchain_data_ingestor
   ```

#### Use Docker Hub (Option 2)
A pre-built docker image can be found and pulled from docker hub
```bash
  docker pull scaraven/blockchain-data-ingestor:latest
  ```

### Environment Variables

- `PORT`: The port on which the service runs (default: `8000`).

## Project Structure

- **`src/main.rs`**: The main application file containing the GraphQL schema and web server logic.
- **`src/sui_rpc/indexer.rs`**: Processing logic which reach outs to the SUI S3 Bucket and formats checkpoint data
- **`src/graphql/schema.rs`**: Defines GraphQL schema options, including querying and subscriptions
- **`src/graphql/types/`**: Defines GraphQL types and implementations from CheckpointData, modify this to add more types or information
- **`Dockerfile`**: Instructions for building the Docker image.

## GraphQL Queries

### Example Queries

#### `Checkpoint Query`
A simple query to test the API:
```graphql
query SuiDataQuery {
  snapshot(startTimestampMs:1737373456199, endTimestampMs:1737373466200 ) {
    transactions {
      transactionId
      timestamp
    }
  }
}
```

Response:
```graphql
{
  "data": {
    "snapshot": {
      "transactions": [
        {
          "transactionId": "AnWNCiqWsFymMT1oNrMdtWn4ySYNx2MoiZpthCesNnQ9",
          "timestamp": 1737373456199
        },
        ...
      ]
    }
  }
}
```

### `Subscription`
Make a subscription over websockets
```graphql
subscription SuiSubscription {
  transactionStream(startTimestampMs:1737373456199, endTimestampMs:1737373456500) {
    transactions {
      transactionId
      timestamp
      gasReport {
        rollingStorageCost
      }
    }
  }
}
```

Response:
```graphql
{
  "data": {
    "transactionStream": {
      "transactions": [
        {
          "transactionId": "AnWNCiqWsFymMT1oNrMdtWn4ySYNx2MoiZpthCesNnQ9",
          "timestamp": 1737373456199,
          "gasReport": {
            "rollingStorageCost": 133844053651600
          }
        },
        ...
      ]
    }
  }
}
{
  "data": {
    ...
  }
}
```

## Acknowledgments

- [Async-GraphQL](https://github.com/async-graphql/async-graphql)
- [Actix Web](https://github.com/actix/actix-web)
- SUI Blockchain documentation

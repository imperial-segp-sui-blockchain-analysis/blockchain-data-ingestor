# Use the official Rust slim image as the base image
FROM rust:1.84

# Set the working directory
WORKDIR /app

# Copy the source code to the container
COPY . .

# Install necessary system dependencies for building the project
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    clang \
    libclang-dev \
    && rm -rf /var/lib/apt/lists/*

RUN export CARGO_NET_GIT_FETCH_WITH_CLI=true

# Build the project
RUN cargo build --release

# Set the command to run the application
# CMD ["./target/release/sui_graphql_service"]
# RUN cargo run

# syntax=docker/dockerfile:1.7
ARG ROCKSDB_VER=v8.10.0

# --- Build RocksDB once ------------------------------------------
FROM debian:bookworm-slim AS rocksdb
ARG ROCKSDB_VER
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates git build-essential pkg-config \
    libsnappy-dev zlib1g-dev libbz2-dev liblz4-dev libzstd-dev \
 && rm -rf /var/lib/apt/lists/*
WORKDIR /tmp
RUN git clone --depth 1 --branch ${ROCKSDB_VER} https://github.com/facebook/rocksdb.git
WORKDIR /tmp/rocksdb
# Build shared lib (enables codecs if the *-dev headers are installed)
RUN make -j"$(nproc)" shared_lib && make install && ldconfig
# Headers now live in /usr/local/include/rocksdb/c.h
# Libs in /usr/local/lib/librocksdb.so*

# --- Rust builder -------------------------------------------------
FROM rust:1.88-slim AS builder
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends \
    build-essential pkg-config clang libclang-dev libssl-dev git \
    libsnappy-dev zlib1g-dev libbz2-dev liblz4-dev libzstd-dev \
 && rm -rf /var/lib/apt/lists/*

# Bring in the RocksDB headers + libs from the previous stage
COPY --from=rocksdb /usr/local/include /usr/local/include
COPY --from=rocksdb /usr/local/lib     /usr/local/lib
RUN ldconfig

# Sanity check so we fail fast if headers aren't there
RUN test -f /usr/local/include/rocksdb/c.h

ENV ROCKSDB_INCLUDE_DIR=/usr/local/include \
    ROCKSDB_LIB_DIR=/usr/local/lib \
    ROCKSDB_STATIC=0 \
    CARGO_NET_GIT_FETCH_WITH_CLI=true

# Warm cache, fetch deps
COPY Cargo.toml ./
# COPY Cargo.lock ./
RUN mkdir src && echo "fn main(){}" > src/main.rs && cargo fetch && rm -rf src

# Build your real sources
COPY src ./src
RUN cargo build --release

# --- Runtime ------------------------------------------------------
FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates libstdc++6 \
    libsnappy1v5 zlib1g libbz2-1.0 liblz4-1 libzstd1 \
 && rm -rf /var/lib/apt/lists/*
# Ship the RocksDB .so we built
COPY --from=rocksdb /usr/local/lib/librocksdb.so* /usr/local/lib/
ENV LD_LIBRARY_PATH=/usr/local/lib
WORKDIR /app
COPY --from=builder /app/target/release/sui_graphql_service ./
CMD ["./sui_graphql_service"]
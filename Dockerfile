# syntax=docker/dockerfile:1.7
ARG ROCKSDB_VER=v8.10.0

# --- Build RocksDB once ------------------------------------------
FROM ubuntu:noble AS rocksdb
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
FROM ubuntu:noble AS builder
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates build-essential pkg-config clang libclang-dev \
    libssl-dev git curl \
    libsnappy-dev zlib1g-dev libbz2-dev liblz4-dev libzstd-dev \
 && rm -rf /var/lib/apt/lists/*

# Install rustup + toolchain
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain 1.88.0
ENV PATH=/root/.cargo/bin:$PATH

# Bring in RocksDB from its stage (unchanged)
COPY --from=rocksdb /usr/local/include /usr/local/include
COPY --from=rocksdb /usr/local/lib     /usr/local/lib
RUN ldconfig
ENV ROCKSDB_INCLUDE_DIR=/usr/local/include \
    ROCKSDB_LIB_DIR=/usr/local/lib \
    ROCKSDB_STATIC=0 \
    CARGO_NET_GIT_FETCH_WITH_CLI=true

WORKDIR /app

# -------------------- CACHE DEPENDENCIES LAYER --------------------
COPY Cargo.toml Cargo.toml
COPY Cargo.lock Cargo.lock


RUN mkdir -p src && printf "fn main(){}\n" > src/main.rs

RUN --mount=type=cache,target=/root/.cargo/registry \
    --mount=type=cache,target=/root/.cargo/git \
    cargo fetch

# -------------------- BUILD SOURCES --------------------
COPY ./src ./src
RUN mkdir -p .cargo
COPY ./.cargo/config.toml .cargo/config.toml

# Build and extract artifact from the cache mount
RUN --mount=type=cache,target=/root/.cargo/registry \
    --mount=type=cache,target=/root/.cargo/git \
    --mount=type=cache,target=/app/target \
    cargo build --release && \
    cp target/release/blockchain-data-ingestor /usr/local/bin/blockchain-data-ingestor

# --- Runtime ------------------------------------------------------
FROM ubuntu:noble AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates libstdc++6 \
    libsnappy1v5 zlib1g libbz2-1.0 liblz4-1 libzstd1 \
 && rm -rf /var/lib/apt/lists/*
# Ship the RocksDB .so we built
COPY --from=rocksdb /usr/local/lib/librocksdb.so* /usr/local/lib/
ENV LD_LIBRARY_PATH=/usr/local/lib
WORKDIR /app

COPY --from=builder /usr/local/bin/blockchain-data-ingestor ./
CMD ["./blockchain-data-ingestor"]

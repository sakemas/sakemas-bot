# syntax=docker/dockerfile:1

FROM rust:1.99.1-slim-bookworm AS builder

WORKDIR /usr/src/sakemas-bot

# g++ は twitter-text、cmake は Opus と aws-lc-sys のビルドに使う
RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config \
    cmake \
    g++ \
    make \
    git \
    && rm -rf /var/lib/apt/lists/*

# ソース変更のたびに全依存をビルドし直さないよう、マニフェストだけで先にビルドする
COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo 'fn main() {}' > src/main.rs \
    && cargo build --release --locked \
    && rm -rf src

COPY src ./src
RUN touch src/main.rs && cargo build --release --locked

FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y --no-install-recommends \
    ffmpeg \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=builder /usr/src/sakemas-bot/target/release/sakemas-bot /app/sakemas-bot

ENV RUST_LOG=info

CMD ["/app/sakemas-bot"]

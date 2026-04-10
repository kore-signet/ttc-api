FROM lukemathwalker/cargo-chef:latest-rust-1 AS chef
WORKDIR /app

FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder 
COPY --from=planner /app/recipe.json recipe.json
RUN apt-get update && apt-get install -y protobuf-compiler
RUN cargo chef cook --release --recipe-path recipe.json
COPY . .
RUN cargo build --release 

FROM debian:trixie-slim AS runtime
WORKDIR /app
RUN apt-get update -y && apt-get install -y wget
COPY --from=builder /app/target/release/ttc-api /usr/local/bin
ENTRYPOINT ["/usr/local/bin/ttc-api"]
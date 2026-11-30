FROM rust:1-slim-bookworm AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY crates/ crates/
COPY frontend/ frontend/
COPY media/ media/
RUN cargo build --release --bin vibesify-server

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /app/target/release/vibesify-server ./vibesify-server
COPY media/ media/
EXPOSE 8080
ENV HOST=0.0.0.0
ENV PORT=8080
ENV RUST_LOG=vibesify_server=info,tower_http=info
CMD ["./vibesify-server"]

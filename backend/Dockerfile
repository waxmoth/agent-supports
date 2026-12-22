FROM rust:1-bookworm AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY tests ./tests
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /app/target/release/agent-supports /usr/local/bin/agent-supports
RUN mkdir -p /data
ENV AGENT_SUPPORTS_BIND=0.0.0.0:8787
ENV AGENT_SUPPORTS_DB_PATH=/data/agent-supports.db
EXPOSE 8787
CMD ["agent-supports"]

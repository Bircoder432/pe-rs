FROM rust:1.98-slim-bookworm AS builder

RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config libssl-dev ca-certificates \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /build

COPY Cargo.toml Cargo.lock ./
COPY src ./src

RUN cargo build --release && strip target/release/pe-rs

FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates tzdata \
    && rm -rf /var/lib/apt/lists/*

RUN useradd --system --create-home --shell /usr/sbin/nologin app

WORKDIR /app

COPY --from=builder /build/target/release/pe-rs /usr/local/bin/pe-rs

RUN mkdir -p /app/posts /app/static /app/wallpapers /app/data && chown -R app:app /app

USER app

ENV LISTEN_ADDR=0.0.0.0 \
    LISTEN_PORT=6769 \
    RUST_LOG=info

EXPOSE 6769

CMD ["pe-rs"]

# Builds with either context: the repo root (Koyeb: Dockerfile location `backend/Dockerfile`) or `backend/`.
FROM rust:1-slim-bookworm AS builder
COPY . /src
RUN if [ -f /src/backend/Cargo.toml ]; then mv /src/backend /app; else mv /src /app; fi
WORKDIR /app
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/backend /usr/local/bin/backend
ENV APP_ENV=production
# The host forwards public traffic to :8000; a platform that sets PORT itself overrides this.
ENV PORT=8000
EXPOSE 8000
CMD ["backend"]

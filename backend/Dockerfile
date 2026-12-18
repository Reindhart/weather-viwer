# Build context: this folder (backend/). On Koyeb set "Work directory" to `backend`.
FROM rust:1-slim-bookworm AS builder
WORKDIR /app
COPY . .
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/backend /usr/local/bin/backend
ENV APP_ENV=production
EXPOSE 8080
CMD ["backend"]

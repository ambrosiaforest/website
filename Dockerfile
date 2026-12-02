FROM rust:1-alpine AS builder
RUN apk add --no-cache musl-dev
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release

FROM alpine:3
RUN adduser -D app
WORKDIR /home/app
COPY --from=builder /app/target/release/website-rs /usr/local/bin/website-rs
COPY --chown=app:app www ./www
USER app

ENV BIND=0.0.0.0:8080
EXPOSE 8080
CMD ["website-rs"]

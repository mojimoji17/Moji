# syntax=docker/dockerfile:1.7
FROM rust:1.85-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock* ./
COPY apps/api apps/api
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release -p commerce-api && cp target/release/commerce-api /commerce-api

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /commerce-api /usr/local/bin/commerce-api
EXPOSE 8080
USER nonroot
ENTRYPOINT ["/usr/local/bin/commerce-api"]

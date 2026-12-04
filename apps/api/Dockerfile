# syntax=docker/dockerfile:1.7
# Toolchain pinned to the version CI and tests run on (MSRV of the dependency tree is 1.89).
FROM rust:1.95-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock* ./
COPY apps/api apps/api
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p commerce-api && cp target/release/commerce-api /commerce-api

# distroless/base (not cc): webauthn-rs links OpenSSL (libssl3) dynamically.
FROM gcr.io/distroless/base-debian12:nonroot
COPY --from=build /commerce-api /usr/local/bin/commerce-api
EXPOSE 8080
USER nonroot
ENTRYPOINT ["/usr/local/bin/commerce-api"]

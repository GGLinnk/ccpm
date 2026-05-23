# Build the ccpkg registry server from the cargo workspace.
# The build context is the repository root: the virtual workspace
# manifest must see every member crate to resolve `ccpkg-server`.
FROM rust:1 AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p ccpkg-server --bin ccpkg

# Minimal runtime carrying only the server binary.
FROM debian:trixie-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/release/ccpkg /usr/local/bin/ccpkg
VOLUME /data
EXPOSE 8080
ENTRYPOINT ["ccpkg"]
CMD ["serve", "--addr", "0.0.0.0:8080", "--data", "/data"]

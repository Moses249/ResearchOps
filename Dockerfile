# syntax=docker/dockerfile:1
FROM scratch AS context-audit
COPY . /context/

FROM rust:slim-bookworm@sha256:bb875b0f8ce726053e259034848c471840e96bfe591fd52556178ae9a05e6126 AS builder
RUN apt-get update && apt-get install -y --no-install-recommends gcc libc6-dev pkg-config \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY web ./web
COPY migrations ./migrations
COPY supabase/migrations ./supabase/migrations
COPY db/local ./db/local
COPY examples/research.json ./examples/research.json
RUN --mount=type=cache,target=/build/target cargo build --locked --release \
    && cp /build/target/release/researchops /build/researchops

FROM debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 researchops \
    && useradd --uid 10001 --gid researchops --no-create-home researchops \
    && mkdir -p /var/lib/researchops /var/lib/researchops-key /var/lib/researchops-db-root /var/lib/researchops-db-app \
    && chown researchops:researchops /var/lib/researchops /var/lib/researchops-key /var/lib/researchops-db-root /var/lib/researchops-db-app
COPY --from=builder /build/researchops /usr/local/bin/researchops
USER 10001:10001
WORKDIR /var/lib/researchops
EXPOSE 8790
STOPSIGNAL SIGINT
ENTRYPOINT ["researchops"]
CMD ["--db", "/var/lib/researchops/researchops.db", "serve", "--container", "--port", "8790"]

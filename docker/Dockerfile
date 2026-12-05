# syntax=docker/dockerfile:1
# The gate image for local qualification: Rust 1.98.0 (same digest gripsack pins), the musl target,
# cargo-tauten 0.6.0, cargo-deny 0.21.0 and the Lean toolchain pinned in proofs/lean-toolchain.
# The base is digest-pinned. Cargo tools and elan are fetched at image build, not qualification.
ARG RUST_IMAGE=rust:1.98.0@sha256:620dbcd124499c59e2406d3741574b5c5838cf9eb9656f0c3a03948f79b02959
FROM ${RUST_IMAGE}

ENV RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo ELAN_HOME=/opt/elan
ENV PATH=/opt/elan/bin:/usr/local/cargo/bin:$PATH

RUN apt-get update && apt-get install -y --no-install-recommends python3 git file zstd xz-utils \
    && rm -rf /var/lib/apt/lists/*
RUN rustup component add rustfmt clippy && rustup target add x86_64-unknown-linux-musl
RUN cargo install cargo-tauten --version 0.6.0 --locked \
    && cargo install cargo-deny --version 0.21.0 --locked && rm -rf /usr/local/cargo/registry
COPY proofs/lean-toolchain /tmp/lean-toolchain
RUN curl -sSfL https://elan.lean-lang.org/elan-init.sh | sh -s -- -y --default-toolchain none \
    && elan toolchain install "$(cat /tmp/lean-toolchain)" && elan default "$(cat /tmp/lean-toolchain)" \
    && chmod -R a+rX /opt/elan /usr/local/rustup /usr/local/cargo
# New Compose volumes inherit these modes so the unprivileged worker can populate the caches.
RUN mkdir -p /cargo /target /work/proofs/.lake && chmod 1777 /cargo /target /work/proofs/.lake
WORKDIR /work

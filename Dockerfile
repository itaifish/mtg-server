# The Rust version matches RUST_TOOLCHAIN in .github/workflows/ci.yml, so the image is built
# with the compiler that CI runs clippy and the tests with.
FROM public.ecr.aws/docker/library/rust:1.100.0-slim-trixie@sha256:24516ae4487ab804e3db145c93f7240e58e225587ab9b7c62ea31a218727bf67 AS builder
RUN apt-get update \
    && apt-get install -y pkg-config libssl-dev ca-certificates curl \
    && curl -fsSL --create-dirs -o /certs/aws-rds-global-bundle.crt https://truststore.pki.rds.amazonaws.com/global/global-bundle.pem \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY server/ server/
COPY engine/ engine/
COPY mtg-server-sdk/ mtg-server-sdk/
# Cargo reads the manifest of every workspace member, so the image needs these
# even though the server does not build them.
COPY bots/contract/rust/ bots/contract/rust/
COPY bots/env/Cargo.toml bots/env/Cargo.toml
COPY bots/encode/Cargo.toml bots/encode/Cargo.toml
COPY bots/bot/Cargo.toml bots/bot/Cargo.toml
RUN cargo build --release --manifest-path server/Cargo.toml --bin mtg-server --bin mtg-admin

FROM public.ecr.aws/docker/library/debian:13-slim@sha256:a99cfc517144bc59b1978475ec53b46ecabec7e43635402ee5b77cc54cd1b20a
# Minimal runtime base: drops the Rust toolchain from the shipped image to shrink
# the OS-package CVE surface. apt-get upgrade pulls the patched Debian 13 packages.
# libssl3 is required at runtime because the binary dynamically links native-tls.
# curl is deliberately absent: it pulls in libcurl4 and libssh2, and nothing at
# runtime needs it. The ALB target group probes /ping over HTTP, not via curl.
ARG PATCH_EPOCH=manual
LABEL os.patch.epoch=$PATCH_EPOCH
RUN apt-get update && apt-get upgrade -y \
    && apt-get install -y --no-install-recommends ca-certificates libssl3 \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /certs/aws-rds-global-bundle.crt /usr/local/share/ca-certificates/aws-rds-global-bundle.crt
RUN update-ca-certificates
ARG APP_USER=mtg
ARG APP_UID=10001
RUN useradd --system --uid "$APP_UID" --no-create-home --shell /usr/sbin/nologin "$APP_USER"
COPY --from=builder /app/target/release/mtg-server /usr/local/bin/mtg-server
# The restore runbook runs mtg-admin as a one-off task from this image.
COPY --from=builder /app/target/release/mtg-admin /usr/local/bin/mtg-admin
USER $APP_UID
EXPOSE 13734
CMD ["mtg-server"]

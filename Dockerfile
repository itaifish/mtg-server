# The Rust version matches RUST_TOOLCHAIN in .github/workflows/ci.yml, so the image is built
# with the compiler that CI runs clippy and the tests with.
FROM public.ecr.aws/docker/library/rust:1.100.0-slim-trixie@sha256:24516ae4487ab804e3db145c93f7240e58e225587ab9b7c62ea31a218727bf67 AS builder
RUN apt-get update \
    && apt-get install -y pkg-config libssl-dev ca-certificates curl \
    && curl -fsSL --create-dirs -o /certs/aws-rds-global-bundle.crt https://truststore.pki.rds.amazonaws.com/global/global-bundle.pem \
    && rm -rf /var/lib/apt/lists/*
# The trained bot runs its network on ONNX Runtime, which the server loads at
# run time. The image is built for linux/amd64 only. The version matches
# bots/bot/scripts/onnxruntime.sh, which installs the library the tests load.
ARG ONNXRUNTIME_VERSION=1.32.0
ARG ONNXRUNTIME_SHA256=bb169b7e374731730d2ae406fb39de7be4b315f413a9132efe896261c31bb503
RUN curl -fsSL -o /tmp/onnxruntime.tgz "https://github.com/microsoft/onnxruntime/releases/download/v${ONNXRUNTIME_VERSION}/onnxruntime-linux-x64-${ONNXRUNTIME_VERSION}.tgz" \
    && echo "${ONNXRUNTIME_SHA256}  /tmp/onnxruntime.tgz" | sha256sum -c - \
    && mkdir /onnxruntime \
    && tar -xzf /tmp/onnxruntime.tgz -C /onnxruntime --strip-components=2 "onnxruntime-linux-x64-${ONNXRUNTIME_VERSION}/lib/libonnxruntime.so.${ONNXRUNTIME_VERSION}" \
    && mv "/onnxruntime/libonnxruntime.so.${ONNXRUNTIME_VERSION}" /onnxruntime/libonnxruntime.so \
    && rm /tmp/onnxruntime.tgz
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY server/ server/
COPY engine/ engine/
COPY mtg-server-sdk/ mtg-server-sdk/
# The bot seat of the server builds on the bot crates: the contract with its
# id tables and schema, the environment, the encoder, and the model loader of
# mtg-bot. The engine's soak feature reads the preset decks of the frontend.
COPY bots/contract/ bots/contract/
COPY bots/env/ bots/env/
COPY bots/encode/ bots/encode/
COPY bots/bot/Cargo.toml bots/bot/build.rs bots/bot/
COPY bots/bot/src/ bots/bot/src/
COPY frontend/src/utils/presetDecks.json frontend/src/utils/presetDecks.json
RUN cargo build --release --manifest-path server/Cargo.toml --features trained-bot --bin mtg-server --bin mtg-admin
# The trained policy the server plays the bot's seat with. This step comes
# after the server build, so a new checkpoint does not rebuild the server.
# The checkpoint id names the GitHub release that holds the file, and the
# checksum pins the file. A missing release or a wrong file fails the build.
ARG BOT_MODEL_CHECKPOINT=exp1-ppo-u00001730
ARG BOT_MODEL_SHA256=8db6e579870cbf1278704e41093edc2f89643da15ed724382462a0de2e89f4d3
ARG BOT_MODEL_URL=https://github.com/itaifish/mtg-server/releases/download/bot-${BOT_MODEL_CHECKPOINT}/policy.onnx
RUN curl -fsSL --create-dirs -o /models/policy.onnx "$BOT_MODEL_URL" \
    && echo "${BOT_MODEL_SHA256}  /models/policy.onnx" | sha256sum -c -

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
COPY --from=builder /onnxruntime/libonnxruntime.so /usr/local/lib/libonnxruntime.so
ENV ORT_DYLIB_PATH=/usr/local/lib/libonnxruntime.so
COPY --from=builder /models/ /models/
ENV MTG_BOT_POLICY_PATH=/models/policy.onnx
# The restore runbook runs mtg-admin as a one-off task from this image.
COPY --from=builder /app/target/release/mtg-admin /usr/local/bin/mtg-admin
USER $APP_UID
EXPOSE 13734
CMD ["mtg-server"]

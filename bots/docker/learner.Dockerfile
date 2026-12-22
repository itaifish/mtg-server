# mtg-learner: the x86_64 learner image for the g6.2xlarge host. The entrypoint is
# `uv run mtg-learner`, so the run's `learner_args` start with the subcommand (`bc`, `ppo` or
# `bench`). The image also carries the x86 `mtg-bot` for `--parity-binary /usr/local/bin/mtg-bot`.
# Build from the repository root:
#   docker build --platform linux/amd64 -f bots/docker/learner.Dockerfile -t mtg-learner .
#
# PyTorch's cu132 wheels bring the CUDA 13.2 libraries they link, so the base only needs the
# CUDA 13.2 environment the NVIDIA container toolkit reads. The host driver must support CUDA 13
# (driver 580 or newer).

# Bookworm has glibc 2.36, older than the 2.39 of the Ubuntu 24.04 runtime, so the binary loads
# there. The Rust version matches RUST_TOOLCHAIN in .github/workflows/ci.yml.
FROM --platform=linux/amd64 public.ecr.aws/docker/library/rust:1.100.0-slim-bookworm@sha256:bb875b0f8ce726053e259034848c471840e96bfe591fd52556178ae9a05e6126 AS builder
ENV CARGO_PROFILE_RELEASE_LTO=fat \
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 \
    CARGO_PROFILE_RELEASE_STRIP=symbols
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY server/Cargo.toml server/Cargo.toml
COPY mtg-server-sdk/Cargo.toml mtg-server-sdk/Cargo.toml
COPY engine/ engine/
COPY bots/contract/ bots/contract/
COPY bots/env/ bots/env/
COPY bots/encode/ bots/encode/
COPY bots/bot/ bots/bot/
COPY bots/docker/stub-unbuilt-members.sh bots/docker/stub-unbuilt-members.sh
COPY frontend/src/utils/presetDecks.json frontend/src/utils/presetDecks.json
RUN bots/docker/stub-unbuilt-members.sh
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/app/target,id=mtg-bot-x86-target,sharing=locked \
    cargo build --locked --release -p mtg-bot \
    && install -D target/release/mtg-bot /out/mtg-bot

FROM --platform=linux/amd64 ghcr.io/astral-sh/uv:0.11.28@sha256:0f36cb9361a3346885ca3677e3767016687b5a170c1a6b88465ec14aefec90aa AS uv

FROM --platform=linux/amd64 nvidia/cuda:13.2.0-base-ubuntu24.04@sha256:36cccda4bebc3b0b1ebe1907ead8169cf144d45df890be871b36b304cf91145a
ARG APP_UID=10001
ARG APP_HOME=/home/mtg
ARG PYTHON_VERSION=3.12.13
ARG ORT_VERSION=1.32.0
COPY --from=uv /uv /usr/local/bin/uv
# uv installs its pinned Python under /opt/python, and the project venv goes in the image, so
# the container needs no network and no writable home to start.
ENV UV_PYTHON_INSTALL_DIR=/opt/python \
    UV_PYTHON=$PYTHON_VERSION \
    UV_PYTHON_DOWNLOADS=manual \
    UV_LINK_MODE=copy \
    UV_COMPILE_BYTECODE=1 \
    UV_NO_CACHE=1 \
    UV_FROZEN=1 \
    UV_NO_SYNC=1
RUN uv python install "$PYTHON_VERSION"
# `torch.compile` on CUDA runs Triton, and Triton builds a small C module for its kernel launcher
# the first time it launches a kernel. Without a C compiler it fails with "Failed to find C
# compiler. Please specify via CC environment variable".
RUN apt-get update \
    && apt-get install -y --no-install-recommends gcc libc6-dev \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /opt/mtg/bots/learner
COPY bots/contract/ /opt/mtg/bots/contract/
COPY bots/learner/pyproject.toml bots/learner/uv.lock ./
RUN UV_NO_SYNC=0 uv sync --extra cuda --no-dev --no-install-project
COPY bots/learner/ ./
RUN UV_NO_SYNC=0 uv sync --extra cuda --no-dev \
    && groupadd --system --gid "$APP_UID" mtg \
    && useradd --system --uid "$APP_UID" --gid "$APP_UID" --create-home --home-dir "$APP_HOME" \
        --shell /usr/sbin/nologin mtg
# `torch.compile` writes the Triton and Inductor caches under HOME by default. Without a home
# directory it fails with "PermissionError: [Errno 13] Permission denied: '/home/mtg'".
ENV HOME=$APP_HOME \
    TRITON_CACHE_DIR=$APP_HOME/.cache/triton \
    TORCHINDUCTOR_CACHE_DIR=$APP_HOME/.cache/torchinductor
# Batches pad to a different width every pass. With expandable segments the allocator grows one
# mapping in place, so blocks freed by a narrow pass serve a wide one, and the learner stays
# inside its `--gpu-memory-mib` budget with less memory held in free blocks.
ENV PYTORCH_CUDA_ALLOC_CONF=expandable_segments:True
COPY --from=builder /out/mtg-bot /usr/local/bin/mtg-bot
# `mtg-bot parity` loads ONNX Runtime at run time. The learner's onnxruntime wheel ships the
# same CPU library, so the binary reuses it.
ENV ORT_DYLIB_PATH=/opt/mtg/bots/learner/.venv/lib/python3.12/site-packages/onnxruntime/capi/libonnxruntime.so.$ORT_VERSION
USER $APP_UID:$APP_UID
ENTRYPOINT ["uv", "run", "mtg-learner"]

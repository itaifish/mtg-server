# mtg-bot-gpu: the x86_64 inference image for the g6.2xlarge host.
# Build from the repository root:
#   docker build --platform linux/amd64 -f bots/docker/gpu.Dockerfile -t mtg-bot-gpu .
#
# The `ort` crate loads ONNX Runtime at run time from ORT_DYLIB_PATH. The prebuilt static archive
# it would otherwise link needs glibc 2.38, and the Amazon Linux 2023 hosts have 2.34. This image
# ships the onnxruntime-gpu library, which PyPI builds against CUDA 13 and cuDNN 9, on the CUDA
# 13.2 cuDNN runtime image. The host driver must support CUDA 13 (driver 580 or newer).

# Bookworm has glibc 2.36, older than the 2.39 of the Ubuntu 24.04 runtime, so the binary loads
# there. The Rust version matches RUST_TOOLCHAIN in .github/workflows/ci.yml.
FROM --platform=linux/amd64 public.ecr.aws/docker/library/rust:1.100.0-slim-bookworm@sha256:bb875b0f8ce726053e259034848c471840e96bfe591fd52556178ae9a05e6126 AS builder
ENV CARGO_PROFILE_RELEASE_LTO=fat \
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 \
    CARGO_PROFILE_RELEASE_STRIP=symbols
WORKDIR /app
COPY . .
RUN bots/docker/stub-unbuilt-members.sh
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/app/target,id=mtg-bot-x86-target,sharing=locked \
    cargo build --locked --release -p mtg-bot \
    && install -D target/release/mtg-bot /out/mtg-bot

FROM --platform=linux/amd64 ghcr.io/astral-sh/uv:0.11.28@sha256:0f36cb9361a3346885ca3677e3767016687b5a170c1a6b88465ec14aefec90aa AS uv

# The wheel only carries the shared libraries, so this stage installs no Python.
FROM --platform=linux/amd64 public.ecr.aws/docker/library/debian:13-slim@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0 AS onnxruntime
ARG ORT_VERSION=1.32.0
COPY --from=uv /uv /usr/local/bin/uv
RUN uv pip install --no-cache --no-deps --python-platform x86_64-manylinux_2_28 \
        --python-version 3.12 --target /wheel "onnxruntime-gpu==$ORT_VERSION" \
    && install -d /out \
    && cp /wheel/onnxruntime/capi/libonnxruntime.so.* \
          /wheel/onnxruntime/capi/libonnxruntime_providers_shared.so \
          /wheel/onnxruntime/capi/libonnxruntime_providers_cuda.so /out/

FROM --platform=linux/amd64 nvidia/cuda:13.2.0-cudnn-runtime-ubuntu24.04@sha256:7a31e9bfb2086e4b1ac08aa8e4718d7860730ecc6a9882d2f1e5ed6239f8ef5b
ARG ORT_VERSION=1.32.0
ARG APP_UID=10001
ARG APP_HOME=/home/mtg
COPY --from=onnxruntime /out/ /opt/onnxruntime/lib/
COPY --from=builder /out/mtg-bot /usr/local/bin/mtg-bot
RUN groupadd --system --gid "$APP_UID" mtg \
    && useradd --system --uid "$APP_UID" --gid "$APP_UID" --create-home --home-dir "$APP_HOME" \
        --shell /usr/sbin/nologin mtg
# The CUDA driver keeps its compiled-kernel cache under HOME.
ENV HOME=$APP_HOME \
    ORT_DYLIB_PATH=/opt/onnxruntime/lib/libonnxruntime.so.$ORT_VERSION \
    LD_LIBRARY_PATH=/opt/onnxruntime/lib
USER $APP_UID:$APP_UID
ENTRYPOINT ["/usr/local/bin/mtg-bot"]

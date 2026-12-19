# mtg-bot-cpu: the arm64 actor image for the c8g.4xlarge hosts.
# Build from the repository root:
#   docker build --platform linux/arm64 -f bots/docker/cpu.Dockerfile -t mtg-bot-cpu .
# The builder runs on the build machine's platform and cross-compiles, so an x86 machine needs
# no arm64 emulation. The final stage has no RUN step for the same reason.

# The Rust version matches RUST_TOOLCHAIN in .github/workflows/ci.yml. Trixie has the glibc of
# the distroless Debian 13 runtime below, so the binary and its libc agree.
FROM --platform=$BUILDPLATFORM public.ecr.aws/docker/library/rust:1.100.0-slim-trixie@sha256:24516ae4487ab804e3db145c93f7240e58e225587ab9b7c62ea31a218727bf67 AS builder
ARG TARGET=aarch64-unknown-linux-gnu
RUN apt-get update \
    && apt-get install -y --no-install-recommends gcc-aarch64-linux-gnu libc6-dev-arm64-cross \
    && apt-get clean \
    && rustup target add "$TARGET"
ENV CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
    CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc \
    AR_aarch64_unknown_linux_gnu=aarch64-linux-gnu-ar \
    CARGO_PROFILE_RELEASE_LTO=fat \
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 \
    CARGO_PROFILE_RELEASE_STRIP=symbols
WORKDIR /app
COPY . .
RUN bots/docker/stub-unbuilt-members.sh
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/app/target,id=mtg-bot-arm64-target,sharing=locked \
    cargo build --locked --release -p mtg-bot --target "$TARGET" \
    && install -D "target/$TARGET/release/mtg-bot" /out/mtg-bot

FROM gcr.io/distroless/cc-debian13:nonroot@sha256:147226966a55b5d45e282d5c504872f2b0abcc2ef2a3a7eba44f8e175f872bdd
COPY --from=builder /out/mtg-bot /usr/local/bin/mtg-bot
# Every mtg-bots image runs as uid and gid 10001, which the host gives the data directory.
USER 10001:10001
ENTRYPOINT ["/usr/local/bin/mtg-bot"]

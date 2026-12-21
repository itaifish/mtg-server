# Experiment 1 images

Three images, built from the repository root. Each Dockerfile has a `<name>.Dockerfile.dockerignore`
next to it that admits only the files the image reads, so the root `.dockerignore` (which the
mtg-server CDK image hash depends on) stays as it is.

| Image | File | Platform | Base | Entrypoint |
|---|---|---|---|---|
| `mtg-bot-cpu` | `cpu.Dockerfile` | linux/arm64 | distroless `cc-debian13:nonroot` | `mtg-bot` |
| `mtg-bot-gpu` | `gpu.Dockerfile` | linux/amd64 | `nvidia/cuda:13.2.0-cudnn-runtime-ubuntu24.04` | `mtg-bot` |
| `mtg-learner` | `learner.Dockerfile` | linux/amd64 | `nvidia/cuda:13.2.0-base-ubuntu24.04` | `uv run mtg-learner` |

```bash
tag="$(git rev-parse --short=12 HEAD)"
docker build --platform linux/arm64 -f bots/docker/cpu.Dockerfile -t mtg-bot-cpu:"$tag" .
docker build --platform linux/amd64 -f bots/docker/gpu.Dockerfile -t mtg-bot-gpu:"$tag" .
docker build --platform linux/amd64 -f bots/docker/learner.Dockerfile -t mtg-learner:"$tag" .
```

Every base image is pinned by digest, and the Rust toolchain matches `RUST_TOOLCHAIN` in CI. The
Rust builds use the release profile with fat LTO, one codegen unit and stripped symbols, set
through `CARGO_PROFILE_RELEASE_*` variables so the workspace profile that the server uses stays
unchanged. The arm64 build cross-compiles on the build machine, so an x86 machine builds it
without emulation.

All three images run as uid and gid 10001. The host scripts give `/var/lib/mtg-bots` to that
user before a container starts.

## ONNX Runtime

The `ort` crate loads ONNX Runtime at run time from `ORT_DYLIB_PATH`, because the static archive
it would link needs glibc 2.38 and Amazon Linux 2023 has 2.34.

- `mtg-bot-gpu` ships `libonnxruntime.so.1.32.0` and the CUDA provider from the `onnxruntime-gpu`
  1.32.0 wheel under `/opt/onnxruntime/lib`. PyPI builds that wheel against CUDA 13 and cuDNN 9,
  so the base is the CUDA 13.2 cuDNN runtime. `libcuda.so.1` comes from the host driver through
  the NVIDIA container toolkit, and the driver must support CUDA 13 (580 or newer).
- `mtg-learner` points `ORT_DYLIB_PATH` at the CPU library in its `onnxruntime` wheel, for
  `mtg-bot parity`.
- `mtg-bot-cpu` ships no ONNX Runtime. The actors call the inference service.

## Checks on the build machine

```bash
docker run --rm mtg-bot-gpu:"$tag" --help
docker run --rm mtg-learner:"$tag" --help
docker run --rm --entrypoint uv mtg-learner:"$tag" run python -c "import torch; print(torch.version.cuda)"
docker run --rm --entrypoint gcc mtg-learner:"$tag" --version
```

`mtg-learner` carries `gcc` because Triton builds its kernel launcher as a C module the first time
`torch.compile` launches a CUDA kernel.

`mtg-bot infer --device cpu` in both x86 images loads ONNX Runtime and the fixture model in
`bots/bot/fixtures/`. The CUDA path needs a GPU host.

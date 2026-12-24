//! Tests of `mtg-bot infer`. The ONNX Runtime tests load the library that
//! `bots/bot/scripts/onnxruntime.sh` installs, or the one ORT_DYLIB_PATH
//! names.

mod batching_test;
mod bench_infer_test;
mod config_test;
mod fetch_test;
mod latency_test;
mod load_with_test;
mod metrics_test;
mod ort_test;
mod parity_test;
mod placement_test;
mod rejected_latest_test;
mod round_trip_test;
mod rows_test;
mod sampling_test;
mod scoring_test;
mod serve_parts_test;
mod serve_stamp_test;
mod session_load_test;
mod stamp_test;
mod support;
mod swap_test;

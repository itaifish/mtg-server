//! The inference service over gRPC. The actor's game loop is synchronous,
//! so this client keeps a single-threaded tokio runtime and blocks on each
//! call.

use mtg_bots_contract::episode::CheckpointId;
use mtg_bots_contract::observations::encode_observations;
use mtg_bots_contract::tensors::ObsRow;
use mtg_bots_contract::view::CandidateIndex;
use tokio::runtime::{Builder, Runtime};
use tonic::transport::{Channel, Endpoint};

use crate::infer::proto::policy_client::PolicyClient;
use crate::infer::proto::{row_result, ActRequest, Empty};
use crate::policy::{check_count, Act, Policy, PolicyError, RowOutcome, Selection};

const SCHEME: &str = "http://";
const NO_RESULT: &str = "the service sent a row with no result";

pub struct RemotePolicy {
    runtime: Runtime,
    client: PolicyClient<Channel>,
}

fn remote(error: impl ToString) -> PolicyError {
    PolicyError::Remote(error.to_string())
}

impl RemotePolicy {
    /// Connects to `endpoint`, a `host:port` such as `10.0.0.5:50051`.
    pub fn connect(endpoint: &str, max_message_bytes: usize) -> Result<Self, PolicyError> {
        let runtime = Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(remote)?;
        let uri = if endpoint.contains("://") {
            endpoint.to_owned()
        } else {
            format!("{SCHEME}{endpoint}")
        };
        let channel = runtime
            .block_on(Endpoint::from_shared(uri).map_err(remote)?.connect())
            .map_err(remote)?;
        let client = PolicyClient::new(channel)
            .max_decoding_message_size(max_message_bytes)
            .max_encoding_message_size(max_message_bytes);
        Ok(Self { runtime, client })
    }

    /// The service's resident checkpoints, the latest first.
    pub fn sessions(&mut self) -> Result<Vec<CheckpointId>, PolicyError> {
        let list = self
            .runtime
            .block_on(self.client.sessions(Empty {}))
            .map_err(remote)?
            .into_inner();
        list.sessions
            .iter()
            .map(|session| session.checkpoint_id.parse().map_err(remote))
            .collect()
    }
}

fn outcome(result: Option<row_result::Result>) -> RowOutcome {
    match result {
        Some(row_result::Result::Act(act)) => {
            let action = u16::try_from(act.action)
                .map_err(|_| format!("the service chose candidate {}", act.action))?;
            Ok(Act {
                action: CandidateIndex(action),
                logp: act.logp,
                value: act.value,
            })
        }
        Some(row_result::Result::Error(message)) => Err(message),
        None => Err(NO_RESULT.to_owned()),
    }
}

impl Policy for RemotePolicy {
    fn act(
        &mut self,
        checkpoint: &CheckpointId,
        rows: &[ObsRow],
        selection: &Selection,
    ) -> Result<Vec<RowOutcome>, PolicyError> {
        let (uniforms, greedy) = match selection {
            Selection::Sample(uniforms) => (uniforms.clone(), false),
            Selection::Greedy => (vec![], true),
        };
        let request = ActRequest {
            checkpoint_id: checkpoint.to_string(),
            observations: encode_observations(rows).map_err(remote)?,
            uniforms,
            greedy,
        };
        let response = self
            .runtime
            .block_on(self.client.act(request))
            .map_err(remote)?
            .into_inner();
        check_count(
            rows.len(),
            response
                .results
                .into_iter()
                .map(|row| outcome(row.result))
                .collect(),
        )
    }
}

//! Where actors put shards and episode logs, and read checkpoint pointers:
//! the run's S3 bucket, or a directory laid out like it.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use aws_config::{load_defaults, BehaviorVersion, SdkConfig};
use aws_sdk_s3::config::{Builder as S3ConfigBuilder, RequestChecksumCalculation};
use aws_sdk_s3::operation::get_object::GetObjectError;
use aws_sdk_s3::primitives::ByteStream;
use aws_sdk_s3::Client;
use thiserror::Error;
use tokio::runtime::{Builder, Runtime};

/// The object tag the actor role requires on every put. S3 lifecycle rules
/// cannot match a prefix with a wildcard such as `runs/*/shards/`, so they
/// match this tag instead.
pub const DATA_TAG_KEY: &str = "mtg-bots-data";
/// A file is written under this extension and renamed into place, so a
/// reader never sees part of it.
const PARTIAL_SUFFIX: &str = "partial";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataTag {
    /// Trajectory shards, which expire after two days.
    Shard,
    /// Episode logs, which move to Infrequent Access after 30 days.
    Episode,
}

const DATA_TAG_VALUES: [(DataTag, &str); 2] =
    [(DataTag::Shard, "shard"), (DataTag::Episode, "episode")];

impl DataTag {
    pub fn value(self) -> &'static str {
        DATA_TAG_VALUES
            .iter()
            .find(|(tag, _)| *tag == self)
            .map(|(_, value)| *value)
            .expect("DATA_TAG_VALUES lists every tag")
    }

    /// The `x-amz-tagging` header value.
    pub fn tagging(self) -> String {
        format!("{DATA_TAG_KEY}={}", self.value())
    }
}

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("cannot put {key}: {message}")]
    Put { key: String, message: String },
    #[error("cannot get {key}: {message}")]
    Get { key: String, message: String },
    #[error("cannot start the S3 client: {0}")]
    Client(String),
}

pub trait ObjectStore: Send {
    fn put(&self, key: &str, bytes: Vec<u8>, tag: DataTag) -> Result<(), StoreError>;
    /// `None` when there is no such object.
    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError>;
}

pub struct S3Store {
    runtime: Runtime,
    client: Client,
    bucket: String,
}

impl S3Store {
    /// A client with the default credential chain, such as the instance
    /// role, and `AWS_REGION`. `endpoint` is as for `with_config`.
    pub fn from_environment(bucket: &str, endpoint: Option<&str>) -> Result<Self, StoreError> {
        let runtime = runtime()?;
        let config = runtime.block_on(load_defaults(BehaviorVersion::latest()));
        Ok(Self::with_config(runtime, &config, bucket, endpoint))
    }

    /// A client for `config`. `endpoint` points the client at another S3
    /// endpoint with path-style addressing, such as a local fake.
    pub fn with_config(
        runtime: Runtime,
        config: &SdkConfig,
        bucket: &str,
        endpoint: Option<&str>,
    ) -> Self {
        let mut builder = S3ConfigBuilder::from(config)
            .request_checksum_calculation(RequestChecksumCalculation::WhenRequired);
        if let Some(endpoint) = endpoint {
            builder = builder.endpoint_url(endpoint).force_path_style(true);
        }
        Self {
            runtime,
            client: Client::from_conf(builder.build()),
            bucket: bucket.to_owned(),
        }
    }
}

pub fn runtime() -> Result<Runtime, StoreError> {
    Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| StoreError::Client(error.to_string()))
}

impl ObjectStore for S3Store {
    fn put(&self, key: &str, bytes: Vec<u8>, tag: DataTag) -> Result<(), StoreError> {
        let request = self
            .client
            .put_object()
            .bucket(&self.bucket)
            .key(key)
            .tagging(tag.tagging())
            .body(ByteStream::from(bytes))
            .send();
        self.runtime
            .block_on(request)
            .map(|_| ())
            .map_err(|error| StoreError::Put {
                key: key.to_owned(),
                message: format!("{error:?}"),
            })
    }

    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        let failed = |message: String| StoreError::Get {
            key: key.to_owned(),
            message,
        };
        let request = self
            .client
            .get_object()
            .bucket(&self.bucket)
            .key(key)
            .send();
        let output = match self.runtime.block_on(request) {
            Ok(output) => output,
            Err(error) => {
                return match error.into_service_error() {
                    GetObjectError::NoSuchKey(_) => Ok(None),
                    other => Err(failed(format!("{other:?}"))),
                }
            }
        };
        let body = self
            .runtime
            .block_on(output.body.collect())
            .map_err(|error| failed(error.to_string()))?;
        Ok(Some(body.into_bytes().to_vec()))
    }
}

/// A directory laid out like the bucket. A run with no bucket keeps its
/// shards here, where a learner on the same host reads them. The tag is
/// not stored.
pub struct DirStore {
    root: PathBuf,
}

impl DirStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
}

impl ObjectStore for DirStore {
    fn put(&self, key: &str, bytes: Vec<u8>, _tag: DataTag) -> Result<(), StoreError> {
        let failed = |message: String| StoreError::Put {
            key: key.to_owned(),
            message,
        };
        let path = self.root.join(key);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| failed(error.to_string()))?;
        }
        let partial = path.with_extension(PARTIAL_SUFFIX);
        fs::write(&partial, bytes).map_err(|error| failed(error.to_string()))?;
        fs::rename(&partial, &path).map_err(|error| failed(error.to_string()))
    }

    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        match fs::read(self.root.join(key)) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(StoreError::Get {
                key: key.to_owned(),
                message: error.to_string(),
            }),
        }
    }
}

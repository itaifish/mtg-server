"""Shards read straight from the run's S3 prefix."""

from __future__ import annotations

from collections.abc import Iterable, Iterator
from dataclasses import dataclass
from typing import Protocol
from urllib.parse import urlparse

import boto3

from mtg_learner.shards import SHARD_SUFFIX

S3_SCHEME = "s3"
SEPARATOR = "/"


class ObjectClient(Protocol):
    def keys(self, bucket: str, prefix: str, start_after: str | None) -> Iterable[str]: ...

    def get(self, bucket: str, key: str) -> bytes: ...


class Boto3Objects:
    def __init__(self) -> None:
        self.client = boto3.client(S3_SCHEME)

    def keys(self, bucket: str, prefix: str, start_after: str | None) -> Iterator[str]:
        paginator = self.client.get_paginator("list_objects_v2")
        options = {"Bucket": bucket, "Prefix": prefix}
        if start_after is not None:
            options["StartAfter"] = start_after
        for page in paginator.paginate(**options):
            for entry in page.get("Contents", []):
                yield str(entry["Key"])

    def sizes(self, bucket: str, prefix: str) -> dict[str, int]:
        paginator = self.client.get_paginator("list_objects_v2")
        return {
            str(entry["Key"]): int(entry["Size"])
            for page in paginator.paginate(Bucket=bucket, Prefix=prefix)
            for entry in page.get("Contents", [])
        }

    def get(self, bucket: str, key: str) -> bytes:
        body: bytes = self.client.get_object(Bucket=bucket, Key=key)["Body"].read()
        return body


@dataclass(frozen=True)
class S3Location:
    bucket: str
    prefix: str

    @classmethod
    def parse(cls, url: str) -> S3Location:
        parsed = urlparse(url)
        if parsed.scheme != S3_SCHEME or not parsed.netloc:
            raise ValueError(f"{url!r} is not s3://<bucket>/<prefix>")
        prefix = parsed.path.lstrip(SEPARATOR)
        if prefix and not prefix.endswith(SEPARATOR):
            prefix += SEPARATOR
        return cls(parsed.netloc, prefix)


class S3ShardStore:
    def __init__(self, location: S3Location, objects: ObjectClient) -> None:
        self.location = location
        self.objects = objects

    def list_keys(self, since_day: str | None) -> Iterable[str]:
        prefix = self.location.prefix
        start = None if since_day is None else prefix + since_day
        keys = self.objects.keys(self.location.bucket, prefix, start)
        return sorted(key[len(prefix) :] for key in keys if key.endswith(SHARD_SUFFIX))

    def read(self, key: str) -> bytes:
        return self.objects.get(self.location.bucket, self.location.prefix + key)

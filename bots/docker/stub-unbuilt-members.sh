#!/bin/sh
# Cargo reads every workspace member before it builds one, and a member whose target files are
# missing fails that read. The images build only mtg-bot, so they copy the manifests of the
# server and of the generated SDK (whose sources are not in git) and give each declared target
# an empty file. Cargo.lock still covers the whole workspace, so `cargo build --locked` works.
set -eu
sed -n 's/^path = "\(.*\)"$/\1/p' server/Cargo.toml | while read -r target; do
	mkdir -p "server/$(dirname "$target")"
	touch "server/$target"
done
mkdir -p mtg-server-sdk/src
touch mtg-server-sdk/src/lib.rs

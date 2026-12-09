#!/bin/bash
cargo b --release
sudo install -Dm755 target/release/tvlauncher /usr/bin/tvlauncher
toolchain_channel=$(sed -n 's/^channel = "\(.*\)"$/\1/p' rust-toolchain.toml)
livetree_bin=$HOME/.nvm/versions/node/v24.14.0/bin
export PATH=$HOME/.rustup/toolchains/$toolchain_channel-aarch64-apple-darwin/bin:$HOME/.cargo/bin:$livetree_bin:$PATH:/opt/homebrew/bin:$HOME/.local/bin
unset toolchain_channel livetree_bin

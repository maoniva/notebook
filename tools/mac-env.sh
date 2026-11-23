# Sourced on the Mac to set the PATH: the toolchain rust-toolchain.toml pins, when the current folder holds it (a
# checkout's root), cargo's own folder, and the folder of Node that holds livetree. A folder of copied scripts with no
# rust-toolchain.toml gets the rest, which is all a script that only runs programs needs.
toolchain_bin=
if [ -r rust-toolchain.toml ]; then
    toolchain_channel=$(sed -n 's/^channel = "\(.*\)"$/\1/p' rust-toolchain.toml)
    toolchain_bin=$HOME/.rustup/toolchains/$toolchain_channel-aarch64-apple-darwin/bin:
fi
livetree_bin=$HOME/.nvm/versions/node/v24.14.0/bin
for node_bin in "$HOME"/.nvm/versions/node/*/bin; do
    if [ ! -x "$livetree_bin/livetree" ] && [ -x "$node_bin/livetree" ]; then
        livetree_bin=$node_bin
    fi
done
export PATH=$toolchain_bin$HOME/.cargo/bin:$livetree_bin:$PATH:/opt/homebrew/bin:$HOME/.local/bin
unset toolchain_channel toolchain_bin livetree_bin node_bin

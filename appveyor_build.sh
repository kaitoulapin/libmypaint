#!/usr/bin/env bash

# Exit early if any command fails
set -e

PKG_PREFIX="mingw-w64-$MSYS2_ARCH"

# The two MinGW jobs use the same host compiler and different target libraries.
export PATH="$(cygpath -u "$USERPROFILE")/.cargo/bin:$PATH"
export RUSTUP_TOOLCHAIN=1.100.1-x86_64-pc-windows-gnu
export RUST_TARGET="$MSYS2_ARCH-pc-windows-gnu"
if ! command -v rustup >/dev/null; then
    installer_dir=$(mktemp -d)
    curl -fsSL https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-gnu/rustup-init.exe \
        -o "$installer_dir/rustup-init.exe"
    "$installer_dir/rustup-init.exe" -y --no-modify-path --default-toolchain none
    rm -f "$installer_dir/rustup-init.exe"
    rmdir "$installer_dir"
fi
rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal --target "$RUST_TARGET"
cargo fetch --manifest-path rust/Cargo.toml --locked --target "$RUST_TARGET"

# Install dependencies
echo "Prefix: $PKG_PREF"
pacman --noconfirm -S --needed \
       base-devel \
       ${PKG_PREFIX}-glib2 \
       ${PKG_PREFIX}-gobject-introspection


# Add m4 directories to the ACLOCAL_PATH
# Remove this if/when the underlying reason for their omission is found
for p in $(pacman --noconfirm -Ql ${PKG_PREFIX}-glib2 | # List files
		  grep "\.m4" | # We only care about the macro files
		  xargs readlink -e | # Make canonical, just in case
		  xargs dirname | # Strip file names from paths
		  sort --unique # Add each dir only once
	  )
do
    echo "Adding additional m4 path: $p"
    ACLOCAL_PATH=$p:$ACLOCAL_PATH
done

export ACLOCAL_PATH
export PWD="$APPVEYOR_BULD_FOLDER"

./autogen.sh
./configure
make distcheck

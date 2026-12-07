# libmypaint - MyPaint brush engine library

[![Translation status](https://hosted.weblate.org/widgets/mypaint/-/libmypaint/svg-badge.svg)](https://hosted.weblate.org/engage/mypaint/?utm_source=widget)
[![Travis Build Status](https://travis-ci.org/mypaint/libmypaint.svg?branch=master)](https://travis-ci.org/mypaint/libmypaint)
[![Appveyor Build Status](https://ci.appveyor.com/api/projects/status/github/mypaint/libmypaint?branch=master&svg=true)](https://ci.appveyor.com/project/jonnor/libmypaint)

This is the brush library used by MyPaint. A number of other painting
programs use it too.

The C library is licensed under the ISC license. [COPYING](./COPYING)

## Build with xmake

To build from a Git checkout or source archive, install xmake 3.1.2 or newer,
a C99 toolchain and Rust 1.100.1 or newer with Cargo. The default configuration
builds the shared brush engine. Fetch the locked Rust dependencies before the
first build. The brush settings and public enums
come from `brushsettings.json` using xmake's built-in Lua and JSON support.
Generated headers and intermediate files live in the build directory.

```sh
cargo fetch --manifest-path rust/Cargo.toml --locked
xmake f -y
xmake
xmake test
xmake install -o ./build/stage
```

Core builds can run offline after Cargo has fetched the locked dependencies.
Use `PKG_CONFIG_PATH` for a custom prefix when enabling optional native integrations.

| Configuration | Effect |
| --- | --- |
| `--kind=static` | Build a static library. The default is shared. |
| `-m debug` | Build with debug symbols and enable assertions in the library. |
| `--legacy_rng=y` | Restore the original Knuth RNG sequence. The default is xoshiro256+. |
| `--lto=y` | Enable full C LTO for the brush engine with GCC or Clang. |
| `--glib=y` | Build GObject boxed types. Uses shared GLib from xrepo, or the installed `gobject-2.0` package with `--system_deps=y`. |
| `--gegl=y` | Build the separate GEGL adapter and its test. Requires native `gegl-0.4` and `gobject-2.0` development packages from the same installation. Also enables GLib in the core. |
| `--i18n=y` | Compile the translations in `po/LINGUAS` using the build host's `msgfmt`. Uses the target gettext runtime and installs catalogs under `share/locale`. |
| `--openmp=y` | Use xrepo's OpenMP recipe to select the compiler flags and runtime. |
| `--rayon=y` | Use Rayon for parallel drawing and color pickup on backends that permit concurrent tile requests. Mutually exclusive with OpenMP. |

Pass these options to `xmake f`. OpenMP and the standalone gettext runtime on
non-Linux targets use xrepo recipes and may need an initial download.
Autotools exposes Rayon as `--enable-rayon`. Rayon uses the Rust standard
library and uses the target's `objcopy` with GNU toolchains to keep Rust
runtime symbols private. Set `RAYON_NUM_THREADS` to select the worker count,
subject to `MYPAINT_MAX_THREADS`.

For cross builds, select the target platform, architecture and toolchain. This example
uses an installed MinGW-w64 toolchain.

```sh
rustup target add x86_64-pc-windows-gnu
cargo fetch --manifest-path rust/Cargo.toml --locked --target x86_64-pc-windows-gnu
xmake f -c -p mingw -a x86_64 --mingw=/path/to/toolchain -y
xmake
```

Run the test binaries on the target OS. Windows CI uses MinGW-w64, which supports
the C99 variable-length arrays in the tests. The pkg-config mode uses native packages.
For a downstream C project, add the staged `lib/pkgconfig` directory to
`PKG_CONFIG_PATH` and use `pkg-config --cflags --libs libmypaint-2.0`
(or `libmypaint-gegl-2.0` for the adapter). For a static build, use
`pkg-config --static --libs libmypaint-2.0`.

### C link-time optimization

C LTO is opt-in. With GCC, configure xmake with
`xmake f -c -m release --toolchain=gcc --lto=y`.
If Clang's default linker cannot link LLVM bitcode, use LLD.

```sh
xmake f -c -m release --toolchain=clang --lto=y --shflags=-fuse-ld=lld --ldflags=-fuse-ld=lld
```

For Autotools, use `./configure --enable-lto CFLAGS='-O3 -DNDEBUG'`.
For Clang with LLD, add `CC='clang -fuse-ld=lld'`.
Static LTO archives require a compatible archiver and a compatible final linker
in the consumer build. Cargo performs Rust LTO separately and supplies a native
object to the C linker.

### Internal Rust package

The `tippy` Cargo package lives in [rust/](rust/). Source files are
grouped by responsibility under `rust/src/`.

- `brush/` implements brush settings and mapping evaluation.
- `surface/` implements pixel operations, including normal blending.
- `rng/` implements the random streams. The `rng.rs` module selects the
  implementation at compile time.
- `ffi/` implements the C ABI. Raw pointers and other unsafe operations
  are confined to this module.

Place new implementations in the corresponding module and add their source
files to `rust_sources` in `Makefile.am` for Autotools and source tarballs.

Both build systems use Cargo to compile the package for the C target and link
its object into libmypaint. The Rust parser uses serde_json for standard brush
presets and jsontape for older syntax. Both build systems use the Cargo lockfile
and run compilation offline. The repository pins Rust
1.100.1 in `rust-toolchain.toml`. With rustup, run `rustup toolchain install`
from the checkout or extracted source directory. For a build outside that
directory, set `RUSTUP_TOOLCHAIN=1.100.1` in the build shell. Run
`cargo fetch --manifest-path rust/Cargo.toml --locked` in the source directory
before configuring with Autotools or building with xmake.
Consumers link libmypaint normally. Run Rust unit tests with
`cargo test --manifest-path rust/Cargo.toml --locked --offline`.

For a custom C toolchain or sysroot, install the corresponding Rust target and
pass its triple to `xmake f --rust_target=<triple>` or
`./configure --host=<host> RUST_TARGET=<triple>`.

### Brush RNG and compatibility

New builds use xoshiro256+ with SplitMix64 seed expansion. The C ABI still
uses the low 30 bits of each seed and returns values in `[0, 1)` at 52-bit
fractional precision. Bulk calls leave pending scalar values available.
Xoshiro256+ yields a different sequence for the same seed, so replay of an
existing stroke can produce different pixels. Use the legacy setting for
the original libmypaint stream.

| Build system | Legacy setting |
| --- | --- |
| xmake | `xmake f --legacy_rng=y` |
| Autotools | `./configure --enable-legacy-rng` |
| Cargo | `--features legacy-rng` |

### Rust source licensing

Original Rust code is available under Apache-2.0 or MIT at your option.
The ported mapping and blending code retains its ISC license and attribution.
The [fastapprox functions](rust/src/surface/pigment/fast_pow.rs) retain their
BSD-3-Clause license and attribution.
The [Knuth implementation](rust/src/rng/knuth.rs) retains its Unlicense
dedication. The [xoshiro256+ implementation](rust/src/rng/xoshiro256_plus.rs)
retains the upstream public-domain notice.

[License texts](rust/LICENSES/) accompany the Rust sources. Release builds
install the applicable license texts in `share/libmypaint/rust-licenses/`.
Use [REUSE](https://reuse.software/) to check the crate's per-file declarations
and export its SPDX inventory.

```sh
reuse --root "$PWD/rust" lint
reuse --root "$PWD/rust" spdx -o rust-sources.spdx
```

GitHub Actions publishes the SPDX inventory and the REUSE JSON report as
the `rust-source-licenses` artifact.

### Migration status

The xmake targets cover the libraries, public headers, translations, pkg-config
metadata and native tests. Autotools still builds the GObject Introspection
bindings, API documentation and release tarballs. Use `./autogen.sh`,
`./configure --enable-introspection` and `make` on a native host that has the
scanner and GLib development files. Add `--enable-gegl` to generate the GEGL
bindings as well. The scanner builds and runs a target helper, which requires an
explicit runner and target libraries in a cross build. Documentation uses
`--enable-docs`, and release packaging uses `make distcheck`.

During the transition, changes to the brush settings schema must work with
both generators. CI compares their public enums, setting and input tables,
and translation references. When changing the library version or ABI, update
the xmake declarations alongside `configure.ac`.

## Autotools dependencies

* All configurations and builds:
  - C compiler, `make` and Rust 1.100.1 or newer with Cargo and the target libraries.
* Most configurations (all except `--disable-introspection --without-glib`):
  - [GObject-Introspection](https://live.gnome.org/GObjectIntrospection)
  - [GLib](https://wiki.gnome.org/Projects/GLib)
* When building from `git` (developer package names vary by distribution):
  - [Python](http://python.org/)
  - [autotools](https://en.wikipedia.org/wiki/GNU_Build_System)
  - [intltool](https://freedesktop.org/wiki/Software/intltool/)
  - [gettext](https://www.gnu.org/software/gettext/gettext.html)
* For `--enable-gegl` (GIMP *does not* require this):
  - [GEGL + BABL](http://gegl.org/)

### Install dependencies (Debian and derivatives)

On recent Debian-like systems, you can type the following
to get started with a standard configuration:

    # apt install -y build-essential
    # apt install -y libgirepository1.0-dev libglib2.0-dev

When building from git:

    # apt install -y python autotools-dev intltool gettext libtool
    
You might also try using your package manager:

    # apt build-dep mypaint # will get additional deps for MyPaint (GUI)
    # apt build-dep libmypaint  # may not exist; included in mypaint

### Install dependencies (Red Hat and derivatives)

The following works on a minimal CentOS 7 installation:

    # yum install -y gcc gobject-introspection-devel glib2-devel

When building from git, you'll want to add:

    # yum install -y git python autoconf intltool gettext libtool
    
You might also try your package manager:

    # yum builddep libmypaint

### Install dependencies (OpenSUSE)

Works with a fresh OpenSUSE Tumbleweed Docker image:

    # zypper install gcc13 gobject-introspection-devel libglib2-devel

When building from git:

    # zypper install git python311 autoconf intltool gettext-tools libtool

Package manager:

    # zypper install libmypaint0

## Build and install with Autotools

MyPaint and libmypaint benefit dramatically from autovectorization and other compiler optimizations.
You may want to set your CFLAGS before compiling (for gcc):

    $ export CFLAGS='-Ofast -ftree-vectorize -fopt-info-vec-optimized -march=native -mtune=native -funsafe-math-optimizations -funsafe-loop-optimizations'

The traditional setup works just fine.

    $ ./autogen.sh    # Only needed when building from git.
    $ ./configure
    # make install
    # ldconfig

### Maintainer mode

We don't ship a `configure` script in our git repository. If you're
building from git, you have to kickstart the build environment with:

    $ git clone https://github.com/mypaint/libmypaint.git
    $ cd libmypaint
    $ ./autogen.sh

This script generates `configure` from `configure.ac`, after running a
few checks to make sure your build environment is broadly OK. It also
regenerates certain important generated headers if they need it.

Folks building from a release tarball don't need to do this: they will
have a `configure` script from the start.

### Configure

    $ ./configure
    $ ./configure --prefix=/tmp/junk/example

There are several MyPaint-specific options.
These can be shown by running

    $ ./configure --help

### Build

    $ make

Once MyPaint is built, you can run the test suite and/or install it.

### Test

    $ make check

This runs all the unit tests.

### Install

    # make install

Uninstall libmypaint with `make uninstall`.

### Check availability

Make sure that pkg-config can see libmypaint before trying to build with it.

    $ pkg-config --list-all | grep -i mypaint

If it's not found, you'll need to add the relevant pkgconfig directory to
the `pkg-config` search path. For example, on CentOS, with a default install:

    # sh -c "echo 'PKG_CONFIG_PATH=/usr/local/lib/pkgconfig' >>/etc/environment"

Make sure ldconfig can see libmypaint as well

    # ldconfig -p |grep -i libmypaint

If it's not found, you'll need to add the relevant lib directory to
the LD_LIBRARY_PATH:
    
    $ export LD_LIBRARY_PATH=/usr/local/lib
    # sh -c "echo 'LD_LIBRARY_PATH=/usr/local/lib' >>/etc/environment

Alternatively, you may want to enable /usr/local for libraries.  Arch and Redhat derivatives:

    # sh -c "echo '/usr/local/lib' > /etc/ld.so.conf.d/usrlocal.conf"
    # ldconfig

## Contributing

The MyPaint project welcomes and encourages participation by everyone.
We want our community to be skilled and diverse,
and we want it to be a community that anybody can feel good about joining.
No matter who you are or what your background is, we welcome you.

Please note that MyPaint is released with a
[Contributor Code of Conduct](CODE_OF_CONDUCT.md).
By participating in this project you agree to abide by its terms.

Please see the file [CONTRIBUTING.md](CONTRIBUTING.md)
for details of how you can begin contributing.

## Making releases

The distribution release can be generated with:

    $ make dist

And it should be checked before public release with:

    $ make distcheck

## Localization

Contribute translations here: <https://hosted.weblate.org/engage/mypaint/>.

The list of languages is maintained in [po/LINGUAS](po/LINGUAS).
Currently this file lists all the languages we have translations for.
It can be regenerated with:

    $ ls po/*.po | sed 's$^.*po/\([^.]*\).po$\1$' | sort > po/LINGUAS

You can also disable languages by removing them from the list if needed.

A list of files where localizable strings can be found is maintained
in `po/POTFILES.in`.

### Strings update

You can update the .po files when translated strings in the code change
using:

    $ cd po && make update-po

When the results of this are pushed, Weblate translators will see the
new strings immediately.

## Documentation

Further documentation can be found in the libmypaint wiki:
<https://github.com/mypaint/libmypaint/wiki>.


## Software using libmypaint

* [MyPaint](https://github.com/mypaint/mypaint)
* [GIMP](https://gitlab.gnome.org/GNOME/gimp/)
* [OpenToonz](https://github.com/opentoonz/opentoonz/)
* [enve](https://github.com/MaurycyLiebner/enve/)

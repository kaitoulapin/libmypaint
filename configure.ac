# AC_OPENMP requires autoconf >= 2.62.
AC_PREREQ(2.62)


## Canonical version number components ##

# API version: see https://github.com/mypaint/libmypaint/wiki/Versioning
# See http://semver.org/ for what this means.

m4_define([libmypaint_api_major], [2])
m4_define([libmypaint_api_minor], [0])
m4_define([libmypaint_api_micro], [0])
m4_define([libmypaint_api_prerelease], [beta])  # may be blank

# ABI version. Changes independently of API version.
# See: https://autotools.io/libtool/version.html
# https://www.gnu.org/software/libtool/manual/html_node/Updating-version-info.html
# The rules are fiddly, and are summarized here.

m4_define([libmypaint_abi_revision], [0])  # increment on every release
m4_define([libmypaint_abi_current], [0])  # inc when add/remove/change interfaces
m4_define([libmypaint_abi_age], [0])  # inc only if changes backward compat


## Derivative version macros ##

# The full version is "major.minor.micro[-prerelease]".

m4_define([libmypaint_version],
          [libmypaint_api_major.libmypaint_api_minor.libmypaint_api_micro])
m4_define([libmypaint_version_full],
          [libmypaint_api_major().libmypaint_api_minor().libmypaint_api_micro()m4_bpatsubst(libmypaint_api_prerelease(), [^\(.\)], [-\1])])

# The API "platform" or "intercompatibility" version.
#
# This one is used for library name prefixes, for introspection
# namespace versions, for gettext domains, and basically anything that
# needs to change when backwards or forwards API compatibility changes.
# Another way of thinking about it: it allows meaningful side by side
# installations of libmypaint.

m4_define([libmypaint_api_platform_version],
          [libmypaint_api_major.libmypaint_api_minor])


## Dependencies ##
m4_define([introspection_required_version], [1.32.0])

AC_INIT([libmypaint],
        [libmypaint_version_full],
        [https://github.com/mypaint/libmypaint/issues],
        [libmypaint],
        [https://github.com/mypaint/libmypaint])

AC_CONFIG_HEADERS([config.h])
AC_CONFIG_MACRO_DIR([m4macros])

AM_INIT_AUTOMAKE([no-define dist-xz no-dist-gzip
                  -Wall -Werror
                  subdir-objects
                  foreign])

LIBMYPAINT_MAJOR_VERSION=libmypaint_api_major
LIBMYPAINT_MINOR_VERSION=libmypaint_api_minor
LIBMYPAINT_MICRO_VERSION=libmypaint_api_micro
LIBMYPAINT_VERSION=libmypaint_version
LIBMYPAINT_VERSION_FULL=libmypaint_version_full
LIBMYPAINT_API_PLATFORM_VERSION=libmypaint_api_platform_version
LIBMYPAINT_API_PLATFORM_VERSION_UL=m4_bpatsubst(libmypaint_api_platform_version(), [[^A-Za-z0-9]], [_])
LIBMYPAINT_ABI_VERSION_INFO=libmypaint_abi_current:libmypaint_abi_revision:libmypaint_abi_age

AC_SUBST(LIBMYPAINT_MAJOR_VERSION)
AC_SUBST(LIBMYPAINT_MINOR_VERSION)
AC_SUBST(LIBMYPAINT_MICRO_VERSION)
AC_SUBST(LIBMYPAINT_PRERELEASE_VERSION)
AC_SUBST(LIBMYPAINT_VERSION)
AC_SUBST(LIBMYPAINT_VERSION_FULL)
AC_SUBST(LIBMYPAINT_API_PLATFORM_VERSION)
AC_SUBST(LIBMYPAINT_API_PLATFORM_VERSION_UL)
AC_SUBST(LIBMYPAINT_ABI_VERSION_INFO)

AC_PROG_CC
AC_PROG_CC_C99
AM_PROG_AR

AC_PROG_INSTALL

# Initialize libtool (default: shared library only).
LT_PREREQ([2.2])
LT_INIT([disable-static win32-dll])

# Initialize maintainer mode
AM_MAINTAINER_MODE([enable])

# Check for pkg-config
PKG_PROG_PKG_CONFIG(0.16)


## Check host and platform ##

AC_CANONICAL_HOST

AC_MSG_CHECKING([for platform])
platform_win32=no
platform_osx=no
case "$host_os" in
  mingw* | cygwin*)
     AC_MSG_RESULT([win32])
     platform_win32=yes
     ;;
  darwin*)
     AC_MSG_RESULT([osx])
     platform_osx=yes
     ;;
  *)
     AC_MSG_RESULT([unix])
esac
AM_CONDITIONAL(PLATFORM_WIN32, test "$platform_win32" = "yes")
AM_CONDITIONAL(PLATFORM_OSX, test "x$platform_osx" = xyes)

## Rust tools for libmypaint's Cargo package ##
AC_ARG_VAR([CARGO], [Cargo executable from Rust 1.100.1 or later])
AC_ARG_VAR([RUSTC], [Rust compiler (1.100.1 or later)])
AC_ARG_VAR([RUST_TARGET], [Rust target triple matching the C compiler])
AC_ARG_VAR([RUSTFLAGS], [additional flags for the Rust compiler])
AC_PATH_PROG([CARGO], [cargo])
AC_PATH_PROG([RUSTC], [rustc])
AS_IF([test -z "$CARGO" || test -z "$RUSTC"],
      [AC_MSG_ERROR([Cargo and rustc from Rust 1.100.1 or later are required to build tippy])])

AC_ARG_ENABLE([legacy-rng],
  [AS_HELP_STRING([--enable-legacy-rng], [use the original Knuth RNG sequence])],
  [AS_CASE([$enableval], [yes|no], [], [AC_MSG_ERROR([--enable-legacy-rng takes yes or no])])],
  [enable_legacy_rng=no])
RUST_CARGO_FLAGS=
AS_IF([test "$enable_legacy_rng" = yes], [
  RUST_CARGO_FLAGS="--features legacy-rng"
  AC_DEFINE([MYPAINT_TEST_LEGACY_RNG], [1], [Use legacy Knuth reference vectors in the RNG test])
])
AM_CONDITIONAL([LEGACY_RNG], [test "$enable_legacy_rng" = yes])

AC_ARG_ENABLE([rayon],
  [AS_HELP_STRING([--enable-rayon], [use Rayon for parallel tile processing])],
  [AS_CASE([$enableval], [yes|no], [], [AC_MSG_ERROR([--enable-rayon takes yes or no])])],
  [enable_rayon=no])
AS_IF([test "$enable_rayon" = yes], [
  AS_IF([test "$enable_openmp" = yes], [AC_MSG_ERROR([choose either Rayon or OpenMP])])
  AC_CHECK_TOOLS([RUST_OBJCOPY], [llvm-objcopy objcopy], [no])
  AS_IF([test "$RUST_OBJCOPY" = no], [AC_MSG_ERROR([Rayon requires objcopy for the target format])])
  RUST_CARGO_FLAGS="$RUST_CARGO_FLAGS --features rayon"
])
AC_SUBST([RUST_CARGO_FLAGS])
AM_CONDITIONAL([RAYON], [test "$enable_rayon" = yes])

AS_IF([test -z "$RUST_TARGET"], [
  AS_CASE([$host_os],
    [mingw*], [RUST_TARGET="$host_cpu-pc-windows-gnu"],
    [AS_IF([test "$build" != "$host" || test "$cross_compiling" = yes],
      [AC_MSG_ERROR([set RUST_TARGET to the Rust target triple for --host=$host])])
     RUST_TARGET=`"$RUSTC" -vV | sed -n 's/^host: //p'`])
])

# Define strdup() in string.h under glibc >= 2.10 (POSIX.1-2008)
CFLAGS="-D_POSIX_C_SOURCE=200809L $CFLAGS"

## Debug ##
AC_MSG_CHECKING([whether to turn on debugging])
AC_ARG_ENABLE(debug,
              AS_HELP_STRING([--enable-debug],
                             [turn on debugging (default=no)])
)

if eval "test x$enable_debug = xyes"; then
  AC_MSG_RESULT([yes])
  CPPDEFINES='HEAVY_DEBUG $CPPDEFINES'
  CCFLAGS='-O0 $CCFLAGS'
  LINKFLAGS='-O0 $LINKFLAGS'
else
  AC_MSG_RESULT([no])
  CCFLAGS='-O3 $CCFLAGS'
  LINKFLAGS='-O3 $LINKFLAGS'
fi

AS_IF([test "x$enable_debug" = xyes], [
  RUST_PROFILE=dev
  RUST_ALIGNMENT_FLAGS=
], [
  RUST_PROFILE=release
  # Keep short Rust entry points and hot loops aligned independently
  # of link order. Both are sensitive to instruction-fetch boundaries.
  RUST_ALIGNMENT_FLAGS="-Cllvm-args=--align-all-functions=6 -Cllvm-args=--align-loops=32"
])
AC_SUBST([RUST_PROFILE])
AC_SUBST([RUST_ALIGNMENT_FLAGS])

AC_ARG_ENABLE([lto],
  [AS_HELP_STRING([--enable-lto], [enable full link-time optimization for C])],
  [AS_CASE([$enableval], [yes|no], [], [AC_MSG_ERROR([--enable-lto takes yes or no])])],
  [enable_lto=no])
AS_IF([test "$enable_lto" = yes], [
  CFLAGS="$CFLAGS -flto"
  LDFLAGS="$LDFLAGS -flto"
  AC_MSG_CHECKING([whether the C compiler and linker support -flto])
  AC_LINK_IFELSE([AC_LANG_PROGRAM([], [])],
    [AC_MSG_RESULT([yes])],
    [AC_MSG_FAILURE([C LTO requires a compiler and linker that support -flto (for example, CC='clang -fuse-ld=lld')])])
])

## Standard maths functions ##
## On Windows, they are provided by the C library (msvcrt or ucrt) ##
if test "x$platform_win32" != "xyes"; then
  AC_SEARCH_LIBS([floorf], [m], [], AC_MSG_ERROR([no floorf]))
  AC_SEARCH_LIBS([powf], [m], [], AC_MSG_ERROR([no powf]))
  AC_SEARCH_LIBS([expf], [m], [], AC_MSG_ERROR([no expf]))
  AC_SEARCH_LIBS([fabsf], [m], [], AC_MSG_ERROR([no fabsf]))
fi

PKG_CONFIG_REQUIRES=""

# Compile and link with the actual toolchains, without running target code.
AC_MSG_CHECKING([whether Cargo can build tippy for $RUST_TARGET])
rm -rf conftest-rust
AS_IF([RUSTC="$RUSTC" CARGO_BUILD_BUILD_DIR=conftest-rust \
       "$CARGO" rustc --manifest-path "$srcdir/rust/Cargo.toml" --locked --offline \
       --target-dir conftest-rust --target "$RUST_TARGET" --profile "$RUST_PROFILE" --lib $RUST_CARGO_FLAGS \
       -- -Crelocation-model=pic $RUST_ALIGNMENT_FLAGS --emit=obj --print=native-static-libs >conftest-rust.log 2>&1], [], [
  cat conftest-rust.log >&AS_MESSAGE_LOG_FD
  AC_MSG_FAILURE([tippy requires Rust 1.100.1 or later with the $RUST_TARGET target libraries and the locked Cargo dependencies. Run cargo fetch --manifest-path rust/Cargo.toml --locked from the source directory])
])
cat conftest-rust.log >&AS_MESSAGE_LOG_FD
RUST_NATIVE_LIBS=
AS_IF([test "$enable_rayon" = yes], [
  RUST_NATIVE_LIBS=`sed -n 's/^note: native-static-libs: //p' conftest-rust.log`
  AS_IF([test -z "$RUST_NATIVE_LIBS"], [AC_MSG_FAILURE([rustc did not report native link libraries for Rayon])])
])
AC_SUBST([RUST_NATIVE_LIBS])
rm -f conftest-rust.log
rust_object=`find conftest-rust -type f -name 'tippy-*.o'`
AS_IF([test -f "$rust_object"], [], [AC_MSG_FAILURE([expected one tippy object from Cargo])])
save_LIBS=$LIBS
LIBS="$rust_object $RUST_NATIVE_LIBS $LIBS"
AC_LINK_IFELSE([AC_LANG_PROGRAM([[#include "$srcdir/tiled-surface-abi.c"
                                  extern void *rng_double_new(long);
                                  extern void rng_double_free(void *);]],
                                [[rng_double_free(rng_double_new(0));]])],
  [AC_MSG_RESULT([yes])],
  [AC_MSG_FAILURE([the Rust object does not link with the C compiler; check CC and RUST_TARGET])])
LIBS=$save_LIBS
rm -rf conftest-rust

## Profiling ##
AC_MSG_CHECKING([whether to turn on profiling])
AC_ARG_ENABLE(profiling,
  AS_HELP_STRING([--enable-profiling],
    [turn on profiling (default=no)])
)

if eval "test x$enable_profiling = xyes"; then
  AC_MSG_RESULT([yes])
  CCFLAGS='-pg $CCFLAGS'
else
  AC_MSG_RESULT([no])
fi

## OpenMP ##
AC_ARG_ENABLE(openmp,
  AS_HELP_STRING([--enable-openmp],
    [compile with OpenMP (default=no)]),
  [AC_OPENMP([CFLAGS="$CFLAGS $OPENMP_CFLAGS"])]
)

AC_SUBST(OPENMP_CFLAGS)

## gperftools ##
AC_ARG_ENABLE(gperftools,
  AS_HELP_STRING([--enable-gperftools],
    [enable gperftools in build, for profiling (default=no)])
)

have_libprofiler="no"
if test "x$enable_gperftools" = xyes; then
  PKG_CHECK_MODULES(LIBPROFILER, libprofiler,
                    have_libprofiler="yes")
fi
AM_CONDITIONAL(HAVE_GPERFTOOLS, test "x$have_libprofiler" = "xyes")

## Docs ##
AC_ARG_ENABLE(docs,
  AS_HELP_STRING([--enable-docs],
    [enable documentation build (default=no)])
)

if test "x$enable_docs" = xyes; then
  AC_MSG_NOTICE([Checking requirements for building docs: doxygen, sphinx + breathe extension])
  AC_CHECK_PROGS(DOXYGEN, doxygen)
  AS_IF(test "x$DOXYGEN" != "x", [], [AC_MSG_ERROR([doxygen is required to build docs])])
  AC_CHECK_PROGS(SPHINX_BUILD, sphinx-build2 sphinx-build-2 sphinx-build3 sphinx-build-3 sphinx-build)
  AS_IF(test "x$SPHINX_BUILD" != "x", [], [AC_MSG_ERROR([sphinx is required to build docs])])
  AC_MSG_CHECKING(for sphinx extension "breathe")
  AS_IF([dnl
  python -c "
import breathe
import breathe.exception
breathe.exception.BreatheError" 2> /dev/null],
  [AC_MSG_RESULT([yes])],
  [AC_MSG_RESULT([no]); AC_MSG_ERROR(the sphinx breathe extension is required to build docs)])
fi
AM_CONDITIONAL(ENABLE_DOCS,
               test "x$DOXYGEN" != "x" && test "x$SPHINX_BUILD" != "x")

## Additional compile flags ##

AX_CHECK_COMPILE_FLAG([-fsanitize=undefined],
  [test x$enable_debug = xyes && CFLAGS="-fsanitize=undefined $CFLAGS"],
  [], [-Werror], [])
AX_CHECK_LINK_FLAG([-fsanitize=undefined],
  [test x$enable_debug = xyes && LDFLAGS="-fsanitize=undefined $LDFLAGS"],
  [], [-Werror], [])

## Internationalization ##
AC_ARG_ENABLE(i18n,
  AS_HELP_STRING([--disable-i18n],
    [disable internationalization (default=no)])
)

if test "x$enable_i18n" != "xno"; then
  enable_i18n="yes"
  GETTEXT_PACKAGE=libmypaint-libmypaint_api_platform_version
  AC_SUBST(GETTEXT_PACKAGE)
  AC_DEFINE_UNQUOTED(GETTEXT_PACKAGE, "$GETTEXT_PACKAGE",
                     [The prefix for our gettext translation domains.])
  AC_SUBST(GETTEXT_PACKAGE)
IT_PROG_INTLTOOL
  AM_GLIB_GNU_GETTEXT

  dnl Debian: stdlib
  dnl Windows, and OSX: -lintl
  AC_SEARCH_LIBS([dgettext], [intl], [], AC_MSG_ERROR([no dgettext]))
fi
AM_CONDITIONAL(HAVE_I18N, test "x$enable_i18n" = "xyes")

GOBJECT_INTROSPECTION_CHECK(introspection_required_version)

## glib ##
AC_ARG_WITH(glib,
  AS_HELP_STRING([--with-glib],
    [use glib (forced on by introspection)])
)

use_glib() {
    test "x$with_glib" = xyes || test "x$found_introspection" = xyes
}

if use_glib; then
  PKG_CHECK_MODULES(GLIB, gobject-2.0)
  AC_DEFINE(MYPAINT_CONFIG_USE_GLIB, 1, [Define to 1 if glib is used])
  PKG_CONFIG_REQUIRES="$PKG_CONFIG_REQUIRES gobject-2.0"
else
  AC_DEFINE(MYPAINT_CONFIG_USE_GLIB, 0, [Define to 1 if glib is used])
fi
AM_CONDITIONAL(WITH_GLIB, use_glib)

## GEGL ##
AC_ARG_ENABLE(gegl,
  AS_HELP_STRING([--enable-gegl],
    [enable GEGL based code in build (yes|no, default=no)])
)

DOXYGEN_EXCLUDED=
if eval "test x$enable_gegl = xyes"; then
  AC_MSG_NOTICE([Checking whether gegl-0.4 or gegl-0.3 is available])
  # Prioritize gegl-0.4
  PKG_CHECK_MODULES(GEGL, gegl-0.4, [GEGL_VERSION=0.4], [
  # Fall back to gegl-0.3
    PKG_CHECK_MODULES(GEGL, gegl-0.3, [GEGL_VERSION=0.3])
])
AC_SUBST(GEGL_VERSION)
else
  DOXYGEN_EXCLUDED="../../gegl/"
fi
AM_CONDITIONAL(ENABLE_GEGL, test "x$enable_gegl" = "xyes")
AC_SUBST(DOXYGEN_EXCLUDED)

# Set pkg-config variables before generation.
AC_SUBST(PKG_CONFIG_REQUIRES)

AC_CONFIG_FILES([
  doc/Doxyfile
  doc/Makefile
  gegl/libmypaint-gegl-]libmypaint_api_platform_version()[.pc:gegl/libmypaint-gegl.pc.in
  gegl/Makefile
  libmypaint-]libmypaint_api_platform_version()[.pc:libmypaint.pc.in
  Makefile
  po/Makefile.in
  tests/Makefile
  tests/gegl/Makefile
])

AC_OUTPUT

echo ""
echo "  Configured libmypaint $LIBMYPAINT_VERSION_FULL"

if test -n "$GEGL_VERSION"; then
  echo "  Using gegl-$GEGL_VERSION"
fi

echo ""


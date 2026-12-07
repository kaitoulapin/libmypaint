ACLOCAL_AMFLAGS = -I m4macros

CLEANFILES = rust-ffi.lo rust-ffi.lo.tmp rust-ffi.$(OBJEXT)

clean-local:
	rm -rf cargo-build

if WITH_GLIB
libmypaint_glib = glib/mypaint-brush.h
endif

## GObject introspection ##

-include $(INTROSPECTION_MAKEFILE)

INTROSPECTION_GIRS =
INTROSPECTION_SCANNER_ARGS = \
    --warn-all \
    --pkg="glib-2.0" \
    --namespace="MyPaint" \
    --nsversion="$(LIBMYPAINT_API_PLATFORM_VERSION)" \
    --identifier-prefix="MyPaint" \
    --symbol-prefix="mypaint_" \
    --add-include-path="$(srcdir)" \
    --add-include-path="`$(PKG_CONFIG) --define-variable=datadir="$(datadir)" --variable=girdir gobject-introspection-1.0`"
INTROSPECTION_COMPILER_ARGS = \
    --includedir="$(srcdir)" \
    --includedir="`$(PKG_CONFIG) --define-variable=datadir="$(datadir)" --variable=girdir gobject-introspection-1.0`"
INTROSPECTION_SCANNER_ENV = CFLAGS="$(CFLAGS)" LDFLAGS="$(LDFLAGS) @LIBS@" CPPFLAGS="$(CPPFLAGS) -I$(srcdir)" CXXFLAGS="$(CXXFLAGS)"

MyPaint_introspectable_headers = \
	mypaint-brush.h					\
	mypaint-brush-settings.h		\
	mypaint-brush-settings-gen.h	\
	mypaint-fixed-tiled-surface.h	\
	mypaint-rectangle.h				\
	mypaint-surface.h				\
	mypaint-tiled-surface.h			\
	fastapprox/fastpow.h 		\
	fastapprox/sse.h 		\
	fastapprox/fastexp.h 		\
	fastapprox/cast.h 		\
	fastapprox/fastlog.h 		\
	$(libmypaint_glib)

if HAVE_INTROSPECTION

introspection_sources = \
	$(MyPaint_introspectable_headers)	\
	brushmodes.c					\
	mypaint-brush-settings.c		\
	operationqueue.c				\
	fifo.c							\
	mypaint.c						\
	helpers.c						\
	mypaint-brush.c					\
	mypaint-fixed-tiled-surface.c	\
	mypaint-tiled-surface.c			\
	tilemap.c

# CAUTION: some of these need to use the underscored API version string.
MyPaint-@LIBMYPAINT_API_PLATFORM_VERSION@.gir: libmypaint-@LIBMYPAINT_API_PLATFORM_VERSION@.la Makefile
MyPaint_@LIBMYPAINT_API_PLATFORM_VERSION_UL@_gir_INCLUDES = GObject-2.0 GLib-2.0
MyPaint_@LIBMYPAINT_API_PLATFORM_VERSION_UL@_gir_CFLAGS = $(AM_CFLAGS) $(AM_CPPFLAGS)
MyPaint_@LIBMYPAINT_API_PLATFORM_VERSION_UL@_gir_LIBS = libmypaint-@LIBMYPAINT_API_PLATFORM_VERSION@.la
MyPaint_@LIBMYPAINT_API_PLATFORM_VERSION_UL@_gir_FILES = $(introspection_sources)
INTROSPECTION_GIRS += MyPaint-@LIBMYPAINT_API_PLATFORM_VERSION@.gir

girdir = $(datadir)/gir-1.0
gir_DATA = $(INTROSPECTION_GIRS)

typelibdir = $(libdir)/girepository-1.0
typelib_DATA = $(INTROSPECTION_GIRS:.gir=.typelib)

CLEANFILES += $(gir_DATA) $(typelib_DATA)

endif # HAVE_INTROSPECTION

## pkg-config file ##

pkgconfigdir = $(libdir)/pkgconfig

pkgconfig_DATA = libmypaint-@LIBMYPAINT_API_PLATFORM_VERSION@.pc

## libmypaint-@LIBMYPAINT_API_PLATFORM_VERSION@ ##

AM_CFLAGS = $(GLIB_CFLAGS) $(OPENMP_CFLAGS)

LIBS = $(GLIB_LIBS) @LIBS@

lib_LTLIBRARIES = libmypaint-@LIBMYPAINT_API_PLATFORM_VERSION@.la

libmypaint_@LIBMYPAINT_API_PLATFORM_VERSION@_la_LDFLAGS = \
    -version-info @LIBMYPAINT_ABI_VERSION_INFO@ \
    -no-undefined

if PLATFORM_WIN32
libmypaint_@LIBMYPAINT_API_PLATFORM_VERSION@_la_LDFLAGS += \
    -Wl,--exclude-symbols,mypaint_composite_dab \
    -Wl,--exclude-symbols,mypaint_brush_alloc \
    -Wl,--exclude-symbols,mypaint_fixed_alloc \
    -Wl,--exclude-symbols,mypaint_fixed_drop \
    -Wl,--exclude-symbols,mypaint_fixed_tile_request_start \
    -Wl,--exclude-symbols,mypaint_fixed_tile_request_end \
    -Wl,--exclude-symbols,mypaint_tiled_surface_layout \
    -Wl,--exclude-symbols,mypaint_tiled_warn_symmetry \
    -Wl,--exclude-symbols,mypaint_tiled_init_storage \
    -Wl,--exclude-symbols,mypaint_tiled_foreach \
    -Wl,--exclude-symbols,mypaint_tiled_pick_accumulate
endif

#    -release @LIBMYPAINT_API_PLATFORM_VERSION@

libmypaint_publicdir = $(includedir)/libmypaint-$(LIBMYPAINT_API_PLATFORM_VERSION)

nobase_libmypaint_public_HEADERS = \
	mypaint-config.h				\
	mypaint-glib-compat.h			\
	mypaint-mapping.h				\
	mypaint-matrix.h	\
	mypaint-symmetry.h	\
	$(MyPaint_introspectable_headers)

LIBMYPAINT_SOURCES = \
	brushmodes.c					\
	config.h						\
	fifo.c							\
	helpers.c						\
	mypaint.c						\
	mypaint.h						\
	mypaint-brush.c					\
	mypaint-brush-settings.c		\
	mypaint-fixed-tiled-surface.c	\
	mypaint-tiled-surface.c			\
	operationqueue.c				\
	tiled-surface-abi.c			\
	tilemap.c

libmypaint_@LIBMYPAINT_API_PLATFORM_VERSION@_la_SOURCES = $(libmypaint_public_HEADERS) $(LIBMYPAINT_SOURCES)
libmypaint_@LIBMYPAINT_API_PLATFORM_VERSION@_la_LIBADD = rust-ffi.lo

rust_sources = rust-toolchain.toml rust/Cargo.toml rust/Cargo.lock rust/src/lib.rs \
	rust/src/brush.rs rust/src/brush/color.rs rust/src/brush/dab.rs rust/src/brush/dynamics.rs rust/src/brush/geometry.rs \
	rust/src/brush/indices.rs \
	rust/src/brush/mapping.rs rust/src/brush/motion.rs rust/src/brush/preset.rs rust/src/brush/preset/json.rs rust/src/brush/smudge.rs rust/src/brush/spacing.rs \
	rust/src/brush/stroke.rs \
	rust/src/surface.rs rust/src/surface/blend.rs rust/src/surface/composite.rs rust/src/surface/dab_mask.rs rust/src/surface/fixed.rs \
	rust/src/surface/pigment.rs rust/src/surface/pigment/fast_pow.rs \
	rust/src/surface/queue.rs rust/src/surface/rectangle.rs rust/src/surface/sampling.rs rust/src/surface/submission.rs rust/src/surface/symmetry.rs rust/src/surface/transaction.rs \
	rust/src/rng.rs rust/src/rng/knuth.rs rust/src/rng/xoshiro256_plus.rs \
	rust/src/ffi.rs rust/src/ffi/allocator.rs rust/src/ffi/blend.rs rust/src/ffi/brush.rs \
	rust/src/ffi/brush_settings.rs rust/src/ffi/brush_settings/data.rs rust/src/ffi/color.rs \
	rust/src/ffi/composite.rs rust/src/ffi/dab.rs rust/src/ffi/dab_mask.rs \
	rust/src/ffi/dynamics.rs rust/src/ffi/fixed_surface.rs rust/src/ffi/geometry.rs rust/src/ffi/mapping.rs \
	rust/src/ffi/pigment.rs rust/src/ffi/preset.rs rust/src/ffi/queue.rs rust/src/ffi/rectangle.rs rust/src/ffi/rng.rs rust/src/ffi/sampling.rs rust/src/ffi/smudge.rs rust/src/ffi/stroke.rs rust/src/ffi/surface.rs rust/src/ffi/symmetry.rs \
	rust/src/ffi/tiled_sampling.rs rust/src/ffi/tiled_surface.rs rust/src/ffi/tiled_transaction.rs

dist_pkgdata_DATA = COPYING
rustlicensedir = $(pkgdatadir)/rust-licenses
dist_rustlicense_DATA = rust/LICENSES/Apache-2.0.txt rust/LICENSES/MIT.txt rust/LICENSES/ISC.txt \
	rust/LICENSES/BSD-3-Clause.txt
if LEGACY_RNG
dist_rustlicense_DATA += rust/LICENSES/Unlicense.txt
else
dist_rustlicense_DATA += rust/LICENSES/LicenseRef-Xoshiro-Public-Domain.txt
endif

# Cargo's staticlib link output enables cross-crate LTO. Both C libraries
# consume the resulting PIC object directly.
rust-ffi.$(OBJEXT): $(rust_sources) Makefile
	$(AM_V_at)rm -rf cargo-build
	$(AM_V_GEN)RUSTC="$(RUSTC)" RUSTFLAGS="$(RUSTFLAGS)" CARGO_BUILD_BUILD_DIR=cargo-build \
		"$(CARGO)" rustc --locked --offline \
		--manifest-path "$(srcdir)/rust/Cargo.toml" --target-dir cargo-build \
		--target "$(RUST_TARGET)" --profile "$(RUST_PROFILE)" --lib $(RNG_CARGO_FLAGS) \
		-- -Crelocation-model=pic $(RUST_ALIGNMENT_FLAGS) --emit=obj
	$(AM_V_at)obj=$$(find cargo-build -type f -name 'tippy-*.o'); \
		test -f "$$obj" || { echo 'Expected one tippy object from Cargo' >&2; exit 1; }; \
		mv "$$obj" $@
	$(AM_V_at)rm -rf cargo-build

# Describe the precompiled PIC object in libtool's native object file format.
rust-ffi.lo: rust-ffi.$(OBJEXT)
	$(AM_V_GEN){ echo '# Generated by Makefile for libtool'; \
		echo "pic_object='rust-ffi.$(OBJEXT)'"; \
		echo "non_pic_object='rust-ffi.$(OBJEXT)'"; } > $@.tmp && mv $@.tmp $@

DISTCLEANFILES = MyPaint-@LIBMYPAINT_API_PLATFORM_VERSION@.gir.files

EXTRA_DIST = \
	$(rust_sources) \
	rust/REUSE.toml \
	xmake/rust.lua \
	xmake.lua \
	xmake/abi.lua \
	xmake/brushsettings.lua \
	xmake/config.h.xmake \
	xmake/generate_brush_settings.lua \
	xmake/i18n.lua \
	xmake/install.lua \
	gegl/xmake.lua \
	tests/xmake.lua \
	tests/check-brushsettings.py \
	brushsettings.json				\
	brushsettings-gen.h				\
	mypaint-brush-settings-gen.h	\
	COPYING							\
	README.md					\
	CONTRIBUTING.md \
	CODE_OF_CONDUCT.md \
	brushmodes.h					\
	fifo.h							\
	generate.py						\
	helpers.h						\
	operationqueue.h				\
	rng-double.h					\
	tiled-surface-private.h			\
	tilemap.h						\
	glib/mypaint-brush.c \
	glib/mypaint-surface-boxed.h

if HAVE_I18N
PODIRS = po
endif

SUBDIRS = \
	.			\
	doc			\
	gegl		\
	tests		\
	$(PODIRS)

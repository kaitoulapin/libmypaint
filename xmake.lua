set_xmakever("3.1.2")
set_project("libmypaint")
set_version("2.0.0-beta")
set_languages("c99")
set_config("kind", "shared")
add_rules("mode.debug", "mode.release")

option("rust_target")
    set_default("auto")
    set_showmenu(true)
    set_description("Override the Rust target triple for the selected C toolchain")
option_end()

option("legacy_rng")
    set_default(false)
    set_showmenu(true)
    set_description("Use the original Knuth RNG sequence")
option_end()

option("lto")
    set_default(false)
    set_showmenu(true)
    set_description("Enable full link-time optimization for the C brush engine")
option_end()

option("system_deps")
    set_default(false)
    set_showmenu(true)
    set_description("Use target pkg-config packages for json-c and optional GLib")
option_end()

option("glib")
    set_default(false)
    set_showmenu(true)
    set_description("Build the GLib and GObject integration")
option_end()

option("gegl")
    set_default(false)
    set_showmenu(true)
    set_description("Build the GEGL adapter using target GEGL 0.4 and GObject packages")
option_end()

option("openmp")
    set_default(false)
    set_showmenu(true)
    set_description("Enable OpenMP in the brush engine")
option_end()

option("i18n")
    set_default(false)
    set_showmenu(true)
    set_description("Build and install translations using the host's msgfmt")
option_end()

if has_config("system_deps") then
    -- A native pkg-config build can start with an empty xmake cache, offline.
    -- OpenMP and standalone libintl use recipes from xrepo when requested.
    if not has_config("openmp") and (not has_config("i18n") or is_plat("linux")) then
        set_policy("network.mode", "private")
    end
    add_requires("pkgconfig::json-c >=0.11", {alias = "json-c"})
else
    -- Darwin exports archive symbols from a dylib unless they are hidden.
    local json_configs = is_plat("macosx") and {cflags = "-fvisibility=hidden"} or nil
    add_requires("json-c 0.18", {system = false, configs = json_configs})
end
local with_glib = has_config("glib") or has_config("gegl")
if with_glib then
    if has_config("system_deps") or has_config("gegl") then
        add_requires("pkgconfig::gobject-2.0", {alias = "glib"})
    else
        add_requires("glib 2.88.1", {system = false, configs = {shared = true}})
    end
end
if has_config("gegl") then
    add_requires("pkgconfig::gegl-0.4", {alias = "gegl"})
end
if has_config("openmp") then
    add_requires("openmp")
end
if has_config("i18n") and not is_plat("linux") then
    add_requires("libintl")
end

includes("xmake/abi.lua", "xmake/brushsettings.lua", "xmake/install.lua", "xmake/i18n.lua", "xmake/rust.lua")

target("mypaint")
    set_kind("$(kind)")
    set_basename("mypaint-2.0")
    add_rules("mypaint.abi", "mypaint.brushsettings", "mypaint.install", "mypaint.rust")
    add_packages("json-c", {public = is_kind("static")})
    add_files("brushmodes.c", "fifo.c", "helpers.c", "operationqueue.c",
              "tilemap.c", "mypaint.c", "mypaint-brush.c",
              "mypaint-brush-settings.c", "mypaint-fixed-tiled-surface.c",
              "mypaint-mapping.c", "mypaint-matrix.c", "mypaint-rectangle.c",
              "mypaint-surface.c", "mypaint-symmetry.c", "mypaint-tiled-surface.c")
    add_configfiles("xmake/config.h.xmake", {filename = "config.h", onlycopy = true})
    if not is_plat("windows", "mingw") then
        add_defines("_POSIX_C_SOURCE=200809L")
        add_syslinks("m", {public = is_kind("static")})
    elseif is_plat("windows") and is_kind("shared") then
        add_rules("utils.symbols.export_all")
    end
    if with_glib then
        add_defines("MYPAINT_CONFIG_USE_GLIB=1", {public = true})
        add_packages("glib", {public = true})
    end
    if has_config("openmp") then
        add_packages("openmp", {public = is_kind("static")})
    end
    if has_config("i18n") then
        add_rules("mypaint.i18n")
        if not is_plat("linux") then
            add_packages("libintl", {public = is_kind("static")})
        end
    end
    on_load(function (target)
        assert(target:is_static() or target:is_shared(), "choose --kind=static or --kind=shared")
        if has_config("lto") then
            target:add("cflags", "-flto", {force = true})
            target:add("shflags", "-flto", {force = true})
            target:add("ldflags", "-flto", {force = true, public = target:is_static()})
            if is_mode("release") then
                target:add("shflags", "-O3")
                target:add("ldflags", "-O3", {public = target:is_static()})
            end
        end
        target:set("configdir", path.join(target:autogendir(), "include"))
        -- The xrepo package exports include/, while upstream uses <json.h>.
        if not has_config("system_deps") then
            target:add("includedirs", path.join(target:pkg("json-c"):installdir(), "include", "json-c"))
        end
    end)
    on_config(function (target)
        if has_config("lto") then
            assert(target:has_tool("cc", "gcc", "clang"), "C LTO requires GCC or Clang")
        end
    end)
target_end()

includes("tests")

if has_config("gegl") then
    includes("gegl")
end

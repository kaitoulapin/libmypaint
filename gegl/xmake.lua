target("mypaint-gegl")
    set_kind("$(kind)")
    set_basename("mypaint-gegl-2.0")
    add_rules("mypaint.abi")
    add_deps("mypaint")
    add_packages("gegl", {public = true})
    add_includedirs(".", {public = true})
    add_files("mypaint-gegl-surface.c", "../glib/mypaint-gegl-glib.c")
    -- The surface header references glib/, and older consumers include the flat path.
    add_headerfiles("mypaint-gegl-surface.h", "../glib/mypaint-gegl-glib.h",
                    "../(glib/mypaint-gegl-glib.h)", {prefixdir = "libmypaint-gegl"})
    add_rules("mypaint.pkgconfig", {template = "gegl/libmypaint-gegl.pc.in"})
    if is_plat("windows") and is_kind("shared") then
        add_rules("utils.symbols.export_all")
    end
target_end()

target("test-gegl-surface")
    set_kind("binary")
    set_default(false)
    add_deps("mypaint-gegl", "mypaint-test-support")
    add_includedirs("../tests")
    add_files("../tests/gegl/test-gegl-surface.c", {undefines = "NDEBUG"})
    set_rundir("$(projectdir)")
    on_load(function (target)
        -- Give large brush strokes a writable directory for their tile swap.
        local swapdir = path.join(target:autogendir(), "swap")
        target:set("runenv", "GEGL_SWAP", path.absolute(swapdir, os.projectdir()))
    end)
    add_tests("default")
target_end()

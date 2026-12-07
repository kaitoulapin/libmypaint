target("mypaint-test-support")
    set_kind("static")
    set_default(false)
    add_deps("mypaint")
    add_files("mypaint-benchmark.c", "mypaint-test-surface.c",
              "mypaint-utils-stroke-player.c", "testutils.c", {undefines = "NDEBUG"})
    -- All fixture paths are relative to the test working directory.
    add_defines('LIBMYPAINT_TESTING_ABS_TOP_SRCDIR="."', {public = true})
    if not is_plat("windows", "mingw") then
        add_defines("_POSIX_C_SOURCE=200809L")
        add_syslinks("m", {public = true})
    end
target_end()

for _, name in ipairs({"test-brush-dab", "test-brush-load", "test-brush-persistence", "test-details",
                       "test-fixed-tiled-surface", "test-mapping", "test-rng", "test-surface-api"}) do
    target(name)
        set_kind("binary")
        set_default(false)
        add_deps("mypaint-test-support")
        -- The RNG test uses standard C assertions, including in release builds.
        add_files(name .. ".c", {undefines = "NDEBUG"})
        if name == "test-rng" and has_config("legacy_rng") then
            add_defines("MYPAINT_TEST_LEGACY_RNG")
        end
        set_rundir("$(projectdir)")
        add_tests("default")
    target_end()
end

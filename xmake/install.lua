rule("mypaint.install")
    add_deps("mypaint.pkgconfig")

    on_load(function (target)
        local publicdir = "lib" .. target:basename()
        target:add("headerfiles", "mypaint-config.h", "mypaint-glib-compat.h",
            "mypaint-mapping.h", "mypaint-matrix.h", "mypaint-symmetry.h",
            "mypaint-brush.h", "mypaint-brush-settings.h", "mypaint-fixed-tiled-surface.h",
            "mypaint-rectangle.h", "mypaint-surface.h", "mypaint-tiled-surface.h",
            path.join(target:autogendir(), "include", "mypaint-brush-settings-gen.h"),
            {prefixdir = publicdir})
        target:add("headerfiles", "fastapprox/fastpow.h", "fastapprox/sse.h",
            "fastapprox/fastexp.h", "fastapprox/cast.h", "fastapprox/fastlog.h",
            {prefixdir = path.join(publicdir, "fastapprox")})
        if has_config("glib") or has_config("gegl") then
            target:add("headerfiles", "glib/mypaint-brush.h", {prefixdir = path.join(publicdir, "glib")})
        end

        local rng_license = has_config("legacy_rng") and "Unlicense.txt"
                            or "LicenseRef-Xoshiro-Public-Domain.txt"
        target:add("installfiles", "COPYING", {prefixdir = "share/libmypaint"})
        target:add("installfiles", "rust/LICENSES/Apache-2.0.txt", "rust/LICENSES/MIT.txt",
            "rust/LICENSES/ISC.txt", "rust/LICENSES/BSD-3-Clause.txt",
            path.join("rust", "LICENSES", rng_license),
            {prefixdir = "share/libmypaint/rust-licenses"})
    end)
rule_end()

rule("mypaint.pkgconfig")
    after_install(function (target)
        local project = import("core.project.project")
        local prefix = target:installdir()
        local pcdir = path.join(target:libdir(), "pkgconfig")
        local fullversion = project.version()
        local vars = {
            prefix = "${pcfiledir}/" .. path.unix(path.relative(prefix, pcdir)),
            exec_prefix = "${prefix}",
            libdir = "${prefix}/" .. path.unix(path.relative(target:libdir(), prefix)),
            includedir = "${prefix}/" .. path.unix(path.relative(target:includedir(), prefix)),
            PACKAGE_NAME = "libmypaint",
            PACKAGE_URL = "https://github.com/mypaint/libmypaint",
            LIBMYPAINT_VERSION = fullversion:match("^[%d.]+"),
            LIBMYPAINT_VERSION_FULL = fullversion,
            LIBMYPAINT_API_PLATFORM_VERSION = fullversion:match("^(%d+%.%d+)"),
            GEGL_VERSION = "0.4",
            PKG_CONFIG_REQUIRES = (has_config("glib") or has_config("gegl")) and "gobject-2.0" or "",
            OPENMP_CFLAGS = "",
            RUST_NATIVE_LIBS = ""
        }
        local template = target:extraconf("rules", "mypaint.pkgconfig", "template") or "libmypaint.pc.in"
        if target:name() == "mypaint" and target:is_static() then
            local libs = {}
            local rust_libs = target:data("mypaint.rust_native_libs")
            if rust_libs then
                table.insert(libs, rust_libs)
            elseif not target:is_plat("windows", "mingw") then
                table.insert(libs, "-lm")
            end
            for _, name in ipairs({"openmp", "libintl"}) do
                local pkg = target:pkg(name)
                if pkg then
                    table.join2(libs, table.wrap(pkg:get("ldflags")))
                    for _, link in ipairs(table.join(pkg:get("links") or {}, pkg:get("syslinks") or {})) do
                        table.insert(libs, "-l" .. link)
                    end
                end
            end
            vars.RUST_NATIVE_LIBS = table.concat(libs, " ")
        end
        local pc = io.readfile(path.join(os.projectdir(), template)):gsub("@([%w_]+)@", vars)
        os.mkdir(pcdir)
        io.writefile(path.join(pcdir, "lib" .. target:basename() .. ".pc"), pc)
    end)

    after_uninstall(function (target)
        os.tryrm(path.join(target:libdir(), "pkgconfig", "lib" .. target:basename() .. ".pc"))
    end)
rule_end()

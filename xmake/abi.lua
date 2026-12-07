rule("mypaint.abi")
    on_load(function (target)
        if not target:is_shared() then return end

        -- libtool current:revision:age is 0:0:0 for the 2.0 API.
        target:set("version", "0.0.0", {soname = true})
        if target:is_plat("mingw") then
            target:set("suffixname", "-0")
            if target:name() == "mypaint" then
                target:add("shflags", "-Wl,--exclude-symbols,mypaint_composite_dab",
                    "-Wl,--exclude-symbols,mypaint_brush_alloc",
                    "-Wl,--exclude-symbols,mypaint_fixed_alloc",
                    "-Wl,--exclude-symbols,mypaint_fixed_drop",
                    "-Wl,--exclude-symbols,mypaint_fixed_tile_request_start",
                    "-Wl,--exclude-symbols,mypaint_fixed_tile_request_end",
                    "-Wl,--exclude-symbols,mypaint_tiled_surface_layout",
                    "-Wl,--exclude-symbols,mypaint_tiled_warn_symmetry",
                    "-Wl,--exclude-symbols,mypaint_tiled_init_storage",
                    "-Wl,--exclude-symbols,mypaint_tiled_foreach",
                    "-Wl,--exclude-symbols,mypaint_tiled_pick_accumulate")
            end
        end
        if target:is_plat("linux", "android", "mingw") then
            -- The dependencies linked from archives are private to the shared library.
            target:add("shflags", "-Wl,--exclude-libs,ALL")
        elseif target:is_plat("macosx") then
            -- Pass the versioned install name directly to the Clang driver as well.
            target:add("shflags", "-install_name", "@rpath/" .. target:soname(),
                "-compatibility_version", "1", "-current_version", "1.0", {force = true})
        end
    end)

    after_install(function (target)
        if target:is_plat("mingw") and target:is_shared() then
            -- MinGW consumers link -lmypaint-2.0, then load libmypaint-2.0-0.dll.
            local implib = path.join(target:libdir(), path.filename(target:artifactfile("implib")))
            os.mv(implib, path.join(target:libdir(), "lib" .. target:basename() .. ".dll.a"))
        end
    end)

    after_uninstall(function (target)
        if target:is_plat("mingw") and target:is_shared() then
            os.tryrm(path.join(target:libdir(), "lib" .. target:basename() .. ".dll.a"))
        end
    end)
rule_end()

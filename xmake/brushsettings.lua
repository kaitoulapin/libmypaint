rule("mypaint.brushsettings")
    on_load(function (target)
        -- Other targets compile against the public enums as soon as this target is ready.
        target:set("policy", "build.fence", true)
        target:add("includedirs", path.join(target:autogendir(), "include"), {public = true})
        target:add("includedirs", target:scriptdir(), {public = true})
        target:add("defines", "MYPAINT_XMAKE_BUILD", {public = true})
    end)

    before_build(function (target)
        import("core.project.depend")
        import("generate_brush_settings", {rootdir = path.join(target:scriptdir(), "xmake")})

        local outdir = path.join(target:autogendir(), "include")
        local public = path.join(outdir, "mypaint-brush-settings-gen.h")
        local private = path.join(outdir, "brushsettings-gen.h")
        local input = path.join(target:scriptdir(), "brushsettings.json")
        depend.on_changed(function ()
            generate_brush_settings(input, public, private)
        end, {
            files = {input, path.join(target:scriptdir(), "xmake", "generate_brush_settings.lua")},
            dependfile = target:dependfile(public),
            changed = not os.isfile(public) or not os.isfile(private)
        })
    end)
rule_end()

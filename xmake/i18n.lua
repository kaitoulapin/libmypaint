rule("mypaint.i18n")
    set_extensions(".po")

    on_load(function (target)
        local domain = "lib" .. target:basename()
        target:add("defines", "HAVE_GETTEXT=1", 'GETTEXT_PACKAGE="' .. domain .. '"')
        local podir = path.join(os.projectdir(), "po")
        for line in io.lines(path.join(podir, "LINGUAS")) do
            for language in line:gsub("#.*", ""):gmatch("%S+") do
                local source = path.join(podir, language .. ".po")
                assert(os.isfile(source), "missing translation listed in po/LINGUAS: " .. source)
                target:add("files", source)
                local catalog = path.join(target:autogendir(), "locale", language, domain .. ".mo")
                target:add("installfiles", catalog, {prefixdir = path.join("share", "locale", language, "LC_MESSAGES")})
            end
        end
    end)

    on_config(function (target)
        local find_tool = import("lib.detect.find_tool")
        local msgfmt = assert(find_tool("msgfmt"), "i18n requires GNU msgfmt on the build host")
        target:data_set("mypaint.msgfmt", msgfmt.program)
    end)

    on_buildcmd_file(function (target, batchcmds, sourcefile, opt)
        local catalogdir = path.join(target:autogendir(), "locale", path.basename(sourcefile))
        local catalog = path.join(catalogdir, "lib" .. target:basename() .. ".mo")
        batchcmds:show_progress(opt.progress, "compiling translation %s", sourcefile)
        batchcmds:mkdir(catalogdir)
        batchcmds:vrunv(target:data("mypaint.msgfmt"), {"-o", catalog .. ".tmp", sourcefile})
        batchcmds:mv(catalog .. ".tmp", catalog)
        batchcmds:add_depfiles(sourcefile)
        batchcmds:set_depmtime(os.mtime(catalog))
        batchcmds:set_depcache(target:dependfile(catalog))
    end)
rule_end()

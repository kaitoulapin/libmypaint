rule("mypaint.rust-rng")
    before_buildcmd(function (target, batchcmds, opt)
        local find_tool = import("lib.detect.find_tool")
        local target_triple = import("core.tools.rustc.target_triple")
        local rustc = assert(find_tool("rustc", {version = true}), "rustc is required to build the brush RNG")
        local triple = get_config("rust_target")
        if not triple or triple == "auto" then
            triple = target_triple(target:plat(), target:arch())
        end
        assert(triple, "set --rust_target to the Rust target triple for this toolchain")

        -- Also request a staticlib so rustc runs cross-crate LTO on the object.
        -- Only the object enters the final C library.
        local sourcefile = path.join("rust", "rng-ffi.rs")
        local obj = target:objectfile(sourcefile)
        local scratch = path.join(path.directory(obj), "rustc")
        table.insert(target:objectfiles(), obj)
        local args = {"--edition=2024", "--crate-type=staticlib", "--crate-name=mypaint_rng",
                      "--emit=obj,link", "--out-dir", scratch, "--target", triple,
                      "-Cpanic=abort", "-Clto=fat", "-Ccodegen-units=1", "-Crelocation-model=pic"}
        if is_mode("debug") then
            -- Keep bounds checks and debug info while optimizing away Rust runtime references.
            table.insert(args, "-Copt-level=2")
            table.insert(args, "-Cdebuginfo=2")
            table.insert(args, "-Cdebug-assertions=yes")
        else
            table.insert(args, "-Copt-level=3")
        end
        table.insert(args, sourcefile)
        batchcmds:show_progress(opt.progress, "compiling Rust RNG for %s", triple)
        batchcmds:mkdir(scratch)
        batchcmds:vrunv(rustc.program, args)
        batchcmds:mv(path.join(scratch, "mypaint_rng.o"), obj)
        batchcmds:rm(scratch)
        batchcmds:add_depfiles(sourcefile, path.join(path.directory(sourcefile), "mypaint_rng.rs"))
        batchcmds:add_depvalues(rustc.program, rustc.version, table.unpack(args))
        batchcmds:set_depmtime(os.mtime(obj))
        batchcmds:set_depcache(target:dependfile(obj))
    end)
rule_end()

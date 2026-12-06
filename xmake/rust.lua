rule("mypaint.rust")
    before_buildcmd(function (target, batchcmds, opt)
        local find_tool = import("lib.detect.find_tool")
        local target_triple = import("core.tools.rustc.target_triple")
        local cargo = assert(find_tool("cargo", {version = true}), "Cargo is required to build the Rust package")
        local rustc = assert(find_tool("rustc", {program = os.getenv("RUSTC"), version = true}), "rustc is required to build the Rust package")
        local triple = get_config("rust_target")
        if not triple or triple == "auto" then
            triple = target_triple(target:plat(), target:arch())
        end
        assert(triple, "set --rust_target to the Rust target triple for this toolchain")

        -- Cargo also requests the staticlib link output, which enables cross-crate LTO.
        local sourcefile = path.join("rust", "src", "lib.rs")
        local manifest = path.join("rust", "Cargo.toml")
        local obj = target:objectfile(sourcefile)
        local scratch = path.absolute(path.join(path.directory(obj), "cargo"))
        local profile = is_mode("debug") and "dev" or "release"
        table.insert(target:objectfiles(), obj)
        local args = {"rustc", "--manifest-path", path.absolute(manifest), "--locked", "--offline",
                      "--target-dir", scratch, "--target", triple, "--profile", profile, "--lib"}
        if get_config("legacy_rng") then
            table.join2(args, "--features", "legacy-rng")
        end
        table.join2(args, "--", "-Crelocation-model=pic", "--emit=obj")
        if profile == "release" then
            -- Match the entry and loop alignment of the Autotools release build.
            table.join2(args, "-Cllvm-args=--align-all-functions=6", "-Cllvm-args=--align-loops=32")
        end
        batchcmds:show_progress(opt.progress, "compiling libmypaint-rust for %s", triple)
        batchcmds:mkdir(path.directory(obj))
        batchcmds:rm(scratch)
        batchcmds:vrunv(cargo.program, args, {envs = {RUSTC = rustc.program, CARGO_BUILD_BUILD_DIR = scratch}})
        -- Cargo can change where it puts intermediate objects under the build directory.
        batchcmds:call(function (pattern, destination)
            local objects = os.files(pattern)
            assert(#objects == 1, "expected one Cargo object matching " .. pattern)
            os.mv(objects[1], destination)
        end, {path.join(scratch, "**", "libmypaint_rust-*.o"), obj})
        batchcmds:rm(scratch)
        batchcmds:add_depfiles("rust-toolchain.toml", manifest, path.join("rust", "Cargo.lock"),
                              table.unpack(os.files(path.join("rust", "src", "**.rs"))))
        batchcmds:add_depvalues(cargo.program, cargo.version, rustc.program, rustc.version,
                               os.getenv("RUSTFLAGS") or "", os.getenv("CARGO_ENCODED_RUSTFLAGS") or "",
                               table.unpack(args))
        batchcmds:set_depmtime(os.mtime(obj))
        batchcmds:set_depcache(target:dependfile(obj))
    end)
rule_end()

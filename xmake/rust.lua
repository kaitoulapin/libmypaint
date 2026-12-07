local function rust_target(triple, target, target_triple)
    if not triple or triple == "auto" then
        return target_triple(target:plat(), target:arch())
    end
    return triple
end

rule("mypaint.rust")
    on_config(function (target)
        if not get_config("rayon") then return end
        local find_tool = import("lib.detect.find_tool")
        local target_triple = import("core.tools.rustc.target_triple")
        local triple = assert(rust_target(get_config("rust_target"), target, target_triple),
                              "set --rust_target to the Rust target triple for this toolchain")
        local rustc = assert(find_tool("rustc", {program = os.getenv("RUSTC")}), "rustc is required for Rayon")
        local source = os.tmpfile() .. ".rs"
        local archive = os.tmpfile() .. ".a"
        io.writefile(source, "pub fn probe() {}\n")
        local out, err = os.iorunv(rustc.program, {"--crate-name", "mypaint_link_probe",
            "--crate-type", "staticlib", "--target", triple, "-Cpanic=abort",
            "--print=native-static-libs", "-o", archive, source})
        os.rm(source)
        os.rm(archive)
        local flags = assert((out .. err):match("native%-static%-libs: ([^\r\n]+)"),
                             "rustc did not report native link libraries for Rayon")
        local public = target:is_static()
        local libs = {}
        local framework = false
        for flag in flags:gmatch("%S+") do
            if framework then
                target:add("frameworks", flag, {public = public})
                table.insert(libs, "-framework " .. flag)
                framework = false
            elseif flag == "-framework" then
                framework = true
            else
                local lib = flag:match("^%-l(.+)$") or flag:match("^(.+)%.lib$")
                assert(lib, "unsupported rustc native link flag: " .. flag)
                target:add("syslinks", lib, {public = public})
                table.insert(libs, "-l" .. lib)
            end
        end
        target:data_set("mypaint.rust_native_libs", table.concat(libs, " "))
    end)

    before_buildcmd(function (target, batchcmds, opt)
        local find_tool = import("lib.detect.find_tool")
        local target_triple = import("core.tools.rustc.target_triple")
        local cargo = assert(find_tool("cargo", {version = true}), "Cargo is required to build the Rust package")
        local rustc = assert(find_tool("rustc", {program = os.getenv("RUSTC"), version = true}), "rustc is required to build the Rust package")
        local triple = assert(rust_target(get_config("rust_target"), target, target_triple),
                              "set --rust_target to the Rust target triple for this toolchain")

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
        if get_config("rayon") then
            table.join2(args, "--features", "rayon")
        end
        table.join2(args, "--", "-Crelocation-model=pic", "--emit=obj")
        if profile == "release" then
            -- Match the entry and loop alignment of the Autotools release build.
            table.join2(args, "-Cllvm-args=--align-all-functions=6", "-Cllvm-args=--align-loops=32")
        end
        batchcmds:show_progress(opt.progress, "compiling tippy for %s", triple)
        batchcmds:mkdir(path.directory(obj))
        batchcmds:rm(scratch)
        batchcmds:vrunv(cargo.program, args, {envs = {RUSTC = rustc.program, CARGO_BUILD_BUILD_DIR = scratch}})
        -- Cargo can change where it puts intermediate objects under the build directory.
        batchcmds:call(function (pattern, destination)
            local objects = os.files(pattern)
            assert(#objects == 1, "expected one Cargo object matching " .. pattern)
            os.mv(objects[1], destination)
        end, {path.join(scratch, "**", "tippy-*.o"), obj})
        if get_config("rayon") and not target:is_plat("windows") then
            -- Keep Rust std implementation symbols out of the C library ABI.
            local objcopy = target:tool("objcopy")
            if not objcopy then
                local tool = find_tool("llvm-objcopy") or find_tool("objcopy")
                objcopy = assert(tool, "Rayon requires objcopy for the target format").program
            end
            batchcmds:vrunv(objcopy, {"--wildcard", "--localize-symbol=_R*", "--localize-symbol=__R*",
                "--localize-symbol=rust_eh_personality", "--localize-symbol=_rust_eh_personality", obj})
            batchcmds:add_depvalues(objcopy)
        end
        batchcmds:rm(scratch)
        batchcmds:add_depfiles("rust-toolchain.toml", "brushsettings.json", manifest,
                              path.join("rust", "Cargo.lock"), path.join("rust", "build.rs"),
                              table.unpack(os.files(path.join("rust", "src", "**.rs"))))
        batchcmds:add_depvalues(cargo.program, cargo.version, rustc.program, rustc.version,
                               os.getenv("RUSTFLAGS") or "", os.getenv("CARGO_ENCODED_RUSTFLAGS") or "",
                               table.unpack(args))
        batchcmds:set_depmtime(os.mtime(obj))
        batchcmds:set_depcache(target:dependfile(obj))
    end)
rule_end()

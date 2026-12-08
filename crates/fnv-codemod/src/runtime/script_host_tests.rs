use super::{gameplay_tests::WorldFixture, tests::host, *};
use crate::{discover, resolve, DiscoveryOptions, Settings};
use fnv_game::{code_mod::Event, game::RunCtx};
use std::{fs, path::Path};
use wasmtime::Trap;

const HELLO: &str = include_str!("../../../../examples/codemods/hello-script/codemod.toml");
const LUA: &str = include_str!("../../../../examples/codemods/hello-script/main.lua");

fn package(path: &Path, manifest: &str, script: &str) -> Package {
    fs::write(path.join("codemod.toml"), manifest).unwrap();
    fs::write(path.join("main.lua"), script).unwrap();
    Package::open(path).unwrap()
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Log {
    type Writer = Self;

    fn make_writer(&'a self) -> Self {
        self.clone()
    }
}

fn add(game: &mut Game<'_>, name: &str) {
    let value = game
        .run_function(
            &XVal::Str(name.into()),
            None,
            vec![XVal::Num(2.0), XVal::Num(3.0)],
            None,
            RunCtx::default(),
        )
        .unwrap();
    assert_eq!(value, XVal::Num(5.0));
}

#[test]
fn hello_script_loads_via_discovery_logs_calls_and_restores_storage() {
    let temp = tempfile::tempdir().unwrap();
    let folder = temp.path().join("codemods/hello-script");
    fs::create_dir_all(&folder).unwrap();
    let pkg = package(&folder, HELLO, LUA);
    let settings = Settings {
        mods: BTreeMap::from([("hello-script".into(), true)]),
        ..Settings::default()
    };
    let options = DiscoveryOptions::default();
    let found = discover(temp.path(), None, &options).unwrap();
    let plan = resolve(&found, &settings, &options, &[], &[]);
    assert_eq!(plan.order, ["hello-script"]);

    let log = Log::default();
    let subscriber = tracing_subscriber::fmt()
        .without_time()
        .with_ansi(false)
        .with_writer(log.clone())
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    let fixture = WorldFixture::combat();
    let mut game = fixture.game();
    let initial = Arc::new(Mutex::new(host()));
    assert!(initial
        .lock()
        .unwrap()
        .load_plan_in_game(&found, &plan, None, &mut game)
        .is_empty());
    Host::attach_to_game(Arc::clone(&initial), &mut game);
    game.queue_code_mod_event(Event::GameLoaded);
    game.run_code_mod_stage(None);
    assert!(String::from_utf8_lossy(&log.0.lock().unwrap())
        .contains("codemod[hello-script]: Hello from Lua"));
    add(&mut game, "HelloScript_Add");

    let mut header = fnv_save::SaveHeader::new(fnv_save::SaveKind::Quick);
    let mut body = fnv_save::SaveBody::new(game.snapshot(), fnv_save::EngineSnapshot::new());
    initial.lock().unwrap().write_save(&mut header, &mut body);
    let encoded = serde_json::to_vec(&body.codemods).unwrap();
    assert_eq!(body.codemods["hello-script"].storage["calls"], b"1");

    let restored = Arc::new(Mutex::new(host()));
    restored
        .lock()
        .unwrap()
        .restore(serde_json::from_slice(&encoded).unwrap())
        .unwrap();
    restored
        .lock()
        .unwrap()
        .load_package_in_game(&pkg, temp.path(), None, &mut game)
        .unwrap();
    Host::attach_to_game(Arc::clone(&restored), &mut game);
    add(&mut game, "HelloScript_Add");
    assert_eq!(
        restored.lock().unwrap().snapshot()["hello-script"].storage["calls"],
        b"2"
    );
}

#[test]
fn script_mods_keep_separate_state_and_resume_the_saved_random_stream() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    let lua = r#"
        function on_config_changed(key)
            storage.set(key, tostring(random.next_u32()))
        end
    "#;
    let a = package(first.path(), HELLO, lua);
    let b = package(
        second.path(),
        &HELLO
            .replace("hello-script", "other-script")
            .replace("\"save\"", "\"save\", \"visual.bones\""),
        lua,
    );
    let mut expected = rng(777, "hello-script", b"gameplay");
    let mut other_expected = rng(777, "other-script", b"gameplay");
    let mut initial = host();
    let fixture = WorldFixture::combat();
    let mut game = fixture.game();
    initial
        .load_package_in_game(&a, first.path(), None, &mut game)
        .unwrap();
    initial
        .load_package_in_game(&b, second.path(), None, &mut game)
        .unwrap();
    assert!(initial.ticker.is_none());
    initial.config_changed("hello-script", "roll").unwrap();
    assert!(initial.snapshot()["other-script"].storage.is_empty());
    initial.config_changed("other-script", "roll").unwrap();

    let saves = initial.snapshot();
    assert_eq!(
        saves["hello-script"].storage["roll"],
        expected.next_u32().to_string().as_bytes()
    );
    assert_eq!(
        saves["other-script"].storage["roll"],
        other_expected.next_u32().to_string().as_bytes()
    );
    let mut restored = host();
    restored.restore(saves).unwrap();
    restored
        .load_package_in_game(&a, first.path(), None, &mut game)
        .unwrap();
    restored.config_changed("hello-script", "roll").unwrap();
    assert_eq!(
        restored.snapshot()["hello-script"].storage["roll"],
        expected.next_u32().to_string().as_bytes(),
    );
}

#[test]
fn restoring_older_save_resets_script_gameplay_rng_to_fresh_draw() {
    let dir = tempfile::tempdir().unwrap();
    let pkg = package(
        dir.path(),
        HELLO,
        "function on_config_changed(key) storage.set(key, tostring(random.next_u32())) end",
    );
    let fixture = WorldFixture::combat();
    let mut host = host();
    host.load_package_in_game(&pkg, dir.path(), None, &mut fixture.game())
        .unwrap();
    host.config_changed("hello-script", "roll").unwrap();
    let fresh = host.snapshot()["hello-script"].storage["roll"].clone();

    // The older save predates this mod and has no record for its active instance.
    host.restore(BTreeMap::new()).unwrap();
    assert!(host.snapshot()["hello-script"].storage.is_empty());
    host.config_changed("hello-script", "roll").unwrap();
    assert_eq!(host.snapshot()["hello-script"].storage["roll"], fresh);
}

#[test]
fn script_host_measures_the_same_wasmtime_fuel_cutoff() {
    let temp = tempfile::tempdir().unwrap();
    let pkg = package(
        temp.path(),
        HELLO,
        "function on_config_changed(key) while true do end end",
    );
    let mut remaining = Vec::new();
    for _ in 0..3 {
        let mut host = host();
        let fixture = WorldFixture::combat();
        host.load_package_in_game(&pkg, temp.path(), None, &mut fixture.game())
            .unwrap();
        let err = host.config_changed("hello-script", "x").unwrap_err();
        assert_eq!(err.downcast_ref::<Trap>(), Some(&Trap::OutOfFuel));
        assert!(!host.gameplay_active("hello-script"));
        remaining.push(host.mods[0].frame_fuel);
    }
    assert_eq!(remaining, [FRAME_FUEL - CALL_FUEL; 3]);
}

#[test]
fn script_host_permissions_are_enforced_in_the_mod_store() {
    let temp = tempfile::tempdir().unwrap();
    let manifest = HELLO.replace("\"events\", \"script.functions\", \"save\"", "");
    let fixture = WorldFixture::combat();
    let script = "function on_init() globals.set(100, 1) end";
    let pkg = package(temp.path(), &manifest, script);
    let mut host = host();
    let mut game = fixture.game();
    host.check(&pkg)
        .expect("check compiles syntax without running on_init");
    let error = host
        .load_package_in_game(&pkg, temp.path(), None, &mut game)
        .unwrap_err();
    assert!(format!("{error:#}").contains("Denied: permission game.write is required"));
    assert!(!host.gameplay_active("hello-script"));
    assert!(host.snapshot().is_empty());

    let allowed = package(
        temp.path(),
        &manifest.replace("permissions = []", "permissions = [\"game.write\"]"),
        script,
    );
    let error = host
        .load_package_in_game(&allowed, temp.path(), None, &mut game)
        .unwrap_err();
    assert!(!format!("{error:#}").contains("permission game.write is required"));
}

#[test]
fn script_paths_refuse_escape_junctions_and_oversize_inputs() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("main.lua"), LUA).unwrap();
    let manifest = HELLO.replace("main.lua", "../main.lua");
    assert!(Manifest::parse(&manifest)
        .unwrap_err()
        .to_string()
        .contains("relative .lua path"));

    crate::files::link_dir(outside.path(), &root.path().join("linked"));
    let pkg = package(
        root.path(),
        &HELLO.replace("main.lua", "linked/main.lua"),
        LUA,
    );
    let error = host().check(&pkg).unwrap_err();
    assert!(format!("{error:#}").contains("open script \"linked/main.lua\""));

    let oversized = " ".repeat(crate::MAX_SCRIPT_BYTES + 1);
    let pkg = package(root.path(), HELLO, &oversized);
    assert!(format!("{:#}", host().check(&pkg).unwrap_err()).contains("read script \"main.lua\""));
}

#[test]
fn script_check_reports_syntax_and_compiles_chunks_in_manifest_order() {
    let temp = tempfile::tempdir().unwrap();
    let pkg = package(temp.path(), HELLO, "function on_init(");
    let err = host().check(&pkg).unwrap_err();
    assert!(format!("{err:#}").contains("main.lua"));

    let pkg = package(
        temp.path(),
        &HELLO.replace("\"main.lua\"", "\"helper.lua\", \"main.lua\""),
        "function on_init() assert(sum() == 6 and type(sum) == 'function') end",
    );
    fs::write(
        temp.path().join("helper.lua"),
        r#"
        function sum()
            local data = {1, 2, 3}
            local total = 0
            for i = 1, 3 do
                if i == 1 then total = total + data[i]
                elseif not false then total = total + data[i]
                else error("unexpected branch") end
            end
            return total
        end
    "#,
    )
    .unwrap();
    let fixture = WorldFixture::combat();
    host()
        .load_package_in_game(&pkg, temp.path(), None, &mut fixture.game())
        .unwrap();
}

#[test]
fn sdk_wit_matches_host_api() {
    let sdk = include_str!("../../../nvforever-codemod/wit/world.wit");
    let host = include_str!("../../../../schemas/codemod/wit/world.wit");
    assert!(sdk.lines().eq(host.lines()));
}

#[test]
fn script_host_v02_check_loads_and_preserves_01_lua_behavior() {
    let temp = tempfile::tempdir().unwrap();
    let manifest_v02 = HELLO
        .replace("api = \"0.1\"", "api = \"0.2\"")
        .replace(
            "\"save\"",
            "\"save\", \"weather.write\", \"vfx.draw\"",
        );
    let lua = format!(
        "{LUA}\nfunction on_config_changed(key)\n\
         local changed, err = mod_scope.clear_layer(key)\n\
         assert(err == nil and changed == false)\n\
         end\n"
    );
    let pkg = package(temp.path(), &manifest_v02, &lua);
    let info = host().check(&pkg).unwrap();
    assert!(info
        .imports
        .iter()
        .any(|import| import == "nvforever:api/mod-scope@0.2.0"));

    let fixture = WorldFixture::combat();
    let mut game = fixture.game();
    let runtime = Arc::new(Mutex::new(host()));
    runtime
        .lock()
        .unwrap()
        .load_package_in_game(&pkg, temp.path(), None, &mut game)
        .unwrap();
    Host::attach_to_game(Arc::clone(&runtime), &mut game);
    add(&mut game, "HelloScript_Add");
    assert_eq!(
        runtime.lock().unwrap().snapshot()["hello-script"].storage["calls"],
        b"1"
    );
    runtime
        .lock()
        .unwrap()
        .config_changed_in_game("hello-script", "absent-layer", &mut game)
        .unwrap();
}

#[test]
fn luau_math_random_rejects_overflow_interval_without_trapping() {
    let dir = tempfile::tempdir().unwrap();
    let script = r#"
function on_init()
    local ok, err = pcall(math.random, -1e308, 1e308)
    assert(not ok, "overflow interval must fail cleanly")
    assert(string.find(tostring(err), "interval too large", 1, true) ~= nil, tostring(err))
    local ok2, err2 = pcall(math.random, 1e308)
    assert(not ok2, "huge upper bound must fail cleanly")
    assert(err2 ~= nil)
    local r = math.random(1, 10)
    assert(r >= 1 and r <= 10 and r == math.floor(r))
end
"#;
    let pkg = package(dir.path(), HELLO, script);
    let fixture = WorldFixture::combat();
    let mut game = fixture.game();
    let mut h = host();
    h.load_package_in_game(&pkg, dir.path(), None, &mut game)
        .unwrap();
    assert!(h.gameplay_active("hello-script"));
}

#[test]
fn js_v01_script_loads_logs_calls_and_restores_storage() {
    let temp = tempfile::tempdir().unwrap();
    let folder = temp.path().join("codemods/hello-js");
    fs::create_dir_all(&folder).unwrap();
    let manifest = r#"
id = "hello-js"
name = "Hello JS"
version = "0.1.0"
api = "0.1"
runtime = "script-host"
scripts = ["helper.js", "main.js"]
authors = ["Test"]
license = "MIT"
description = "JS 0.1 parity test"
permissions = ["events", "script.functions", "save"]
function-prefix = "HelloJs_"
"#;
    fs::write(folder.join("codemod.toml"), manifest).unwrap();
    fs::write(folder.join("helper.js"), "function addNums(a, b) { return a + b; }\n").unwrap();
    fs::write(
        folder.join("main.js"),
        r#"
let addId;
function onInit() {
    if (nvforever.modScope !== undefined) {
        throw new Error("0.1 JS must not expose modScope");
    }
    nvforever.events.subscribe("game-loaded");
    addId = nvforever.script.registerFunction("HelloJs_Add", [
        { name: "a", kind: "int" },
        { name: "b", kind: "int" },
    ], "int");
}
function onEvent(kind, _data) {
    if (kind === "game-loaded") {
        nvforever.log.info("Hello from QuickJS");
    }
}
function onCall(id, args, _context) {
    if (id !== addId) {
        throw new Error("unknown function ID");
    }
    const total = addNums(args[0], args[1]);
    const calls = Number(nvforever.storage.get("calls") || "0");
    nvforever.storage.set("calls", String(calls + 1));
    return total;
}
"#,
    )
    .unwrap();
    let pkg = Package::open(&folder).unwrap();
    host().check(&pkg).unwrap();

    let log = Log::default();
    let subscriber = tracing_subscriber::fmt()
        .without_time()
        .with_ansi(false)
        .with_writer(log.clone())
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    let fixture = WorldFixture::combat();
    let mut game = fixture.game();
    let initial = Arc::new(Mutex::new(host()));
    initial
        .lock()
        .unwrap()
        .load_package_in_game(&pkg, temp.path(), None, &mut game)
        .unwrap();
    Host::attach_to_game(Arc::clone(&initial), &mut game);
    game.queue_code_mod_event(Event::GameLoaded);
    game.run_code_mod_stage(None);
    assert!(String::from_utf8_lossy(&log.0.lock().unwrap())
        .contains("codemod[hello-js]: Hello from QuickJS"));
    add(&mut game, "HelloJs_Add");
    let snap = initial.lock().unwrap().snapshot();
    assert_eq!(snap["hello-js"].storage["calls"], b"1");

    let restored = Arc::new(Mutex::new(host()));
    restored.lock().unwrap().restore(snap).unwrap();
    restored
        .lock()
        .unwrap()
        .load_package_in_game(&pkg, temp.path(), None, &mut game)
        .unwrap();
    Host::attach_to_game(Arc::clone(&restored), &mut game);
    add(&mut game, "HelloJs_Add");
    assert_eq!(
        restored.lock().unwrap().snapshot()["hello-js"].storage["calls"],
        b"2"
    );
}

#[test]
#[ignore = "run after building the Rust SDK Wasm test fixture"]
fn compiled_rust_sdk_template_handles_game_events_and_vm_calls() {
    let wasm = fs::read(std::env::var_os("NVF_RUST_SDK_COMPONENT").expect("SDK fixture component"))
        .unwrap();
    let manifest = Manifest::parse(include_str!(
        "../../../../templates/codemod-rust-template/codemod.toml"
    ))
    .unwrap();
    let log = Log::default();
    let subscriber = tracing_subscriber::fmt()
        .without_time()
        .with_ansi(false)
        .with_writer(log.clone())
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    let fixture = WorldFixture::combat();
    let mut game = fixture.game();
    let host = Arc::new(Mutex::new(host()));
    host.lock()
        .unwrap()
        .load_in_game(&manifest, &wasm, &mut game)
        .unwrap();
    Host::attach_to_game(Arc::clone(&host), &mut game);
    game.queue_code_mod_event(Event::GameLoaded);
    game.run_code_mod_stage(None);
    assert!(String::from_utf8_lossy(&log.0.lock().unwrap()).contains("Hello from the Rust SDK"));
    add(&mut game, "MyMod_Add");
}

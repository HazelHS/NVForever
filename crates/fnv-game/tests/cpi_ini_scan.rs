//! An authored CPI-style startup scan through Script Runner and file APIs.

use fnv_esm::{LoadOrder, Plugin, Schema};
use fnv_game::GameData;
use fnv_game::game::{Game, GameConfig};
use fnv_game::mod_files::{self, Roots};
use fnv_game::script_runner::Moment;
use fnv_game::trace::EventKind;
use fnv_script::{FunctionTable, vm::XVal};
use fnv_sim::{FormStore, RefTable, World};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const SCAN: &str = r#"
array_var files
array_var icons
int index
string_var filename
string_var path
let files := GetFiles "cOnFiG/ConsistentPipboyIcons"
while index < (ar_Size files)
    let filename := files[index]
    let path := sv_Construct "Data/Config/ConsistentPipboyIcons/%z" filename
    let icons := ReadArrayFromFile path
    if (ar_Size icons) != 2
        PrintToConsole "malformed INI: %z" filename
    else
        PrintToConsole "loaded %z: %z" filename (icons[1])
    endif
    let index += 1
loop
let files := GetFilesInFolder "Config/ConsistentPipboyIcons" "*.txt"
if (ar_Size files) > 0
    PrintToConsole "explicit glob: %g %z" (ar_Size files) (files[0])
endif
let files := GetFiles "Config/Neighbor"
if (ar_Size files) > 0
    PrintToConsole "sibling directory: %g %z" (ar_Size files) (files[0])
endif
"#;

struct DataDir(PathBuf);

impl DataDir {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("nvf-cpi-{}-{nonce}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    fn write(&self, path: &str, content: &str) {
        let path = self.0.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn startup_prints<'a>(game: &'a mut Game<'_>) -> Vec<&'a str> {
    let runs = game.run_script_runner(Moment::Restart);
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(runs[0].result, Ok(()), "{:?}", game.console_out);
    game.events
        .iter()
        .filter_map(|event| match &event.kind {
            EventKind::ScriptPrint { text, .. } => Some(text.as_str()),
            EventKind::CallFailed { .. } | EventKind::ScriptError { .. } => {
                panic!("{:?}", event.kind)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn startup_ignores_non_ini_entries_and_preserves_ini_diagnostics() {
    // Only this exact child changes the process-wide file roots.
    const CASE: &str =
        "cpi_ini_scan::startup_ignores_non_ini_entries_and_preserves_ini_diagnostics";
    const CHILD: &str = "NVF_CPI_INI_SCAN_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([CASE, "--exact", "--nocapture"])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    assert!(
        std::env::args().any(|arg| arg == "--exact") && std::env::args().any(|arg| arg == CASE)
    );

    let dir = DataDir::new();
    dir.write("Data/NVSE/Plugins/Scripts/GR_Cpi.txt", SCAN);
    let bytes = super::common::tes4();
    let plugins = [Plugin::parse(&bytes, "Fixture.esm".into()).unwrap()];
    let order = LoadOrder::new(&plugins).unwrap();
    let schemas = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas");
    let schema = Schema::load_dir(schemas.join("fnv")).unwrap();
    let functions = schemas.join("script/functions.json");
    let catalogue = serde_json::from_slice(&std::fs::read(&functions).unwrap()).unwrap();
    let forms = FormStore::build(&order, &schema);
    let refs = RefTable::build(&order, &schema);
    let data = GameData::build(
        &order,
        &schema,
        FunctionTable::load(&functions).unwrap(),
        &catalogue,
        &refs,
    );
    let game = || {
        Game::new(
            &data,
            World::new(&forms, &refs, Default::default()),
            GameConfig {
                strict: true,
                ..Default::default()
            },
        )
    };

    mod_files::set_roots(Roots {
        read: vec![dir.0.join("Data")],
        ..Default::default()
    });
    assert!(
        startup_prints(&mut game()).is_empty(),
        "no Config directory is a no-op"
    );

    dir.write(
        "Data/Config/ConsistentPipboyIcons/__folder_managed_by_vortex",
        "",
    );
    dir.write("Data/Config/ConsistentPipboyIcons/.gitkeep", "");
    dir.write(
        "Data/Config/ConsistentPipboyIcons/README.txt",
        "instructions",
    );
    dir.write(
        "Data/Config/ConsistentPipboyIcons/_Items.INI",
        "@Fixture.esm:000800\t$items.dds\n",
    );
    dir.write(
        "Data/Config/ConsistentPipboyIcons/broken.ini",
        "Path=broken.dds\n",
    );
    dir.write("Data/Config/Neighbor/sibling.txt", "instructions");
    // The host lists this filename. The game-relative array reader reads the
    // matching file in NVForever's GameRoot overlay, as it does for loose files.
    dir.write(
        "Overlay/GameRoot/Data/Config/ConsistentPipboyIcons/weapons.ini",
        "@Fixture.esm:000801\t$weapons.dds\n",
    );
    mod_files::set_roots(Roots {
        read: vec![dir.0.join("IndexedMod"), dir.0.join("Data")],
        write: Some(dir.0.join("Overlay")),
        hosted_from: Some(0),
        list: Some(std::sync::Arc::new(|folder| {
            if folder == "config\\consistentpipboyicons" {
                vec![
                    "config\\consistentpipboyicons\\.deployed".into(),
                    "config\\consistentpipboyicons\\weapons.ini".into(),
                ]
            } else {
                Vec::new()
            }
        })),
        lookup: Some(std::sync::Arc::new(|_| 0)),
        ..Default::default()
    });

    let mut game = game();
    assert_eq!(
        startup_prints(&mut game),
        [
            "loaded _Items.INI: items.dds",
            "malformed INI: broken.ini",
            "loaded weapons.ini: weapons.dds",
            "explicit glob: 1 README.txt",
            "sibling directory: 1 sibling.txt",
        ]
    );
    let query = r#"
array_var a
Begin Function {}
    let a := GetFilesInFolder "Config/ConsistentPipboyIcons"
    SetFunctionValue (ar_Size a)
End
"#;
    assert_eq!(
        game.run_query(query, Default::default()).unwrap(),
        XVal::Num(7.0)
    );
}

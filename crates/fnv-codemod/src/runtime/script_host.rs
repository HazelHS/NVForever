use super::{Data, InstanceIdentity};
use crate::modifiers::{InstanceGeneration, TierKind};
use crate::{Manifest, Package, Runtime, ScriptLanguage};
use anyhow::{ensure, Context, Result};
use fnv_vfs::Vfs;
use std::sync::OnceLock;
use wasmtime::{
    component::{Component, Instance},
    Engine, Store,
};

// Built from crates/fnv-codemod/luau-host. The bytes never come from a mod package.
const LUAU_HOST: &[u8] = include_bytes!("../../assets/luau_host.wasm");
// Built from crates/fnv-codemod/js-host. The bytes never come from a mod package.
const JS_HOST: &[u8] = include_bytes!("../../assets/js_host.wasm");
type ScriptFiles = [(String, Vec<u8>)];

pub(super) struct GuestStart<'a> {
    pub(super) identity: InstanceIdentity,
    pub scripts: Option<&'a ScriptFiles>,
    pub check_only: bool,
    pub generation: InstanceGeneration,
    /// Which store this is: gameplay, visual or motion.
    pub tier: TierKind,
    /// The motion worker it is (0: the main instance, and every other store).
    pub worker: u8,
}

pub(super) enum PackageSource {
    Wasm(Vec<u8>),
    ScriptHost(Vec<(String, Vec<u8>)>, ScriptLanguage),
}

impl PackageSource {
    pub(super) fn read(package: &Package, vfs: Option<&Vfs>) -> Result<Self> {
        match package.manifest.runtime {
            Runtime::Wasm => Ok(Self::Wasm(package.read_bytes(vfs)?)),
            Runtime::ScriptHost | Runtime::Luau | Runtime::Js => {
                let lang = package
                    .manifest
                    .script_language()?
                    .context("script runtime requires a script language")?;
                Ok(Self::ScriptHost(package.scripts()?, lang))
            }
        }
    }

    pub(super) fn borrow(&self) -> Source<'_> {
        match self {
            Self::Wasm(bytes) => Source::Wasm(bytes),
            Self::ScriptHost(scripts, lang) => Source::ScriptHost(scripts, *lang),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Source<'a> {
    Wasm(&'a [u8]),
    ScriptHost(&'a ScriptFiles, ScriptLanguage),
}

impl<'a> Source<'a> {
    pub(super) fn wasm(manifest: &Manifest, bytes: &'a [u8]) -> Result<Self> {
        ensure!(
            manifest.runtime == Runtime::Wasm,
            "load script-host via a package"
        );
        Ok(Self::Wasm(bytes))
    }

    pub(super) fn component(self) -> &'a [u8] {
        match self {
            Self::Wasm(bytes) => bytes,
            Self::ScriptHost(_, lang) => bundled(lang),
        }
    }

    pub(super) fn scripts(self) -> Option<&'a ScriptFiles> {
        match self {
            Self::Wasm(_) => None,
            Self::ScriptHost(files, _) => Some(files),
        }
    }

    pub(super) fn script_language(self) -> Option<ScriptLanguage> {
        match self {
            Self::Wasm(_) => None,
            Self::ScriptHost(_, lang) => Some(lang),
        }
    }
}

/// The trusted bundled interpreter bytes for a script language (serves both `0.1` and `0.2`).
pub(super) fn bundled(lang: ScriptLanguage) -> &'static [u8] {
    match lang {
        ScriptLanguage::Luau => LUAU_HOST,
        ScriptLanguage::Js => JS_HOST,
    }
}

type Cell = OnceLock<Result<Component, wasmtime::Error>>;

pub(super) fn component(engine: &Engine, lang: ScriptLanguage) -> Result<Component> {
    // The untrusted bytes path never uses these cells. All Hosts share one
    // Engine; each bundled script host has its own compiled component cell.
    static LUAU: Cell = OnceLock::new();
    static JS: Cell = OnceLock::new();
    let cell = match lang {
        ScriptLanguage::Luau => &LUAU,
        ScriptLanguage::Js => &JS,
    };
    cell.get_or_init(|| Component::new(engine, bundled(lang)))
        .as_ref()
        .cloned()
        .map_err(|e| anyhow::anyhow!("compile bundled script host {lang:?}: {e:#}"))
}

pub(super) async fn prepare(
    instance: &Instance,
    store: &mut Store<Data>,
    files: &ScriptFiles,
) -> wasmtime::Result<Result<(), String>> {
    let prepare = instance
        .get_typed_func::<(&ScriptFiles,), (Result<(), String>,)>(&mut *store, "prepare-scripts")?;
    let (result,) = prepare.call_async(store, (files,)).await?;
    Ok(result)
}

pub(super) async fn eval_repl(
    instance: &Instance,
    store: &mut Store<Data>,
    source: &str,
) -> wasmtime::Result<Result<String, String>> {
    let func = instance
        .get_typed_func::<(&str,), (Result<String, String>,)>(&mut *store, "eval-repl")?;
    let (result,) = func.call_async(store, (source,)).await?;
    Ok(result)
}

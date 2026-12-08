// SPDX-License-Identifier: MIT OR Apache-2.0
//! Unified QuickJS script host for NVForever Code Mods (`api = "0.1"` and `api = "0.2"`).
//!
//! Built with `rquickjs` targeting `wasm32-wasip2`. At load time it queries
//! `codemod.api-version()` and exposes `nvforever.modScope` strictly when
//! `api == "0.2"`.
use rquickjs::{
    qjs, CatchResultExt, CaughtError, Context, Ctx, Function, Module, Object, Persistent, Runtime,
    Value as JsValue,
};
use std::cell::RefCell;
use std::ffi::CString;

mod api;
mod api_v02;
mod api_v03;
mod payload;

#[allow(
    clippy::too_many_arguments,
    reason = "the canonical ABI flattens WIT records"
)]
mod bindings {
    wit_bindgen::generate!({
        path: "../../nvforever-codemod/wit-v03",
        inline: r#"
        package nvforever:script-host;

        world sandbox {
            include nvforever:api/rust-sdk-v03@0.3.0;
            export prepare-scripts: func(files: list<tuple<string, list<u8>>>) -> result<_, string>;
            export eval-repl: func(source: string) -> result<string, string>;
        }
    "#,
        world: "sandbox",
        with: {
            "nvforever:api/types@0.1.0": nvforever_codemod::types,
            "nvforever:api/log@0.1.0": nvforever_codemod::log,
            "nvforever:api/game-time@0.1.0": nvforever_codemod::game_time,
            "nvforever:api/random@0.1.0": nvforever_codemod::random,
            "nvforever:api/codemod@0.1.0": nvforever_codemod::codemod,
            "nvforever:api/forms@0.1.0": nvforever_codemod::forms,
            "nvforever:api/refs@0.1.0": nvforever_codemod::refs,
            "nvforever:api/actors@0.1.0": nvforever_codemod::actors,
            "nvforever:api/inventory@0.1.0": nvforever_codemod::inventory,
            "nvforever:api/quests@0.1.0": nvforever_codemod::quests,
            "nvforever:api/globals@0.1.0": nvforever_codemod::globals,
            "nvforever:api/script@0.1.0": nvforever_codemod::script,
            "nvforever:api/storage@0.1.0": nvforever_codemod::storage,
            "nvforever:api/events@0.1.0": nvforever_codemod::events,
            "nvforever:api/hooks@0.1.0": nvforever_codemod::hooks,
            "nvforever:api/config@0.1.0": nvforever_codemod::config,
            "nvforever:api/ui@0.1.0": nvforever_codemod::ui,
            "nvforever:api/visual-bones@0.1.0": nvforever_codemod::visual_bones,
            "nvforever:api/nif-data@0.1.0": nvforever_codemod::nif_data,
            "nvforever:api/world-query@0.1.0": nvforever_codemod::world_query,
            "nvforever:api/modifier-types@0.2.0": nvforever_codemod::v02::modifier_types,
            "nvforever:api/mod-scope@0.2.0": nvforever_codemod::v02::mod_scope,
            "nvforever:api/weather-sky@0.2.0": nvforever_codemod::v02::weather_sky,
            "nvforever:api/vfx-render@0.2.0": nvforever_codemod::v02::vfx_render,
            "nvforever:api/audio-3d@0.2.0": nvforever_codemod::v02::audio_3d,
            "nvforever:api/physics-movement@0.2.0": nvforever_codemod::v02::physics_movement,
            "nvforever:api/input-camera@0.2.0": nvforever_codemod::v02::input_camera,
            "nvforever:api/animations@0.2.0": nvforever_codemod::v02::animations,
            "nvforever:api/spatial-query@0.2.0": nvforever_codemod::v02::spatial_query,
            "nvforever:api/events-v02@0.2.0": nvforever_codemod::v02::events_v02,
            "nvforever:api/hud-overlay@0.2.0": nvforever_codemod::v02::hud_overlay,
            "nvforever:api/combat-pipeline@0.2.0": nvforever_codemod::v02::combat_pipeline,
            "nvforever:api/content@0.2.0": nvforever_codemod::v02::content,
            "nvforever:api/ai-patrols@0.2.0": nvforever_codemod::v02::ai_patrols,
            "nvforever:api/dialogue-audio@0.2.0": nvforever_codemod::v02::dialogue_audio,
            "nvforever:api/quests-world@0.2.0": nvforever_codemod::v02::quests_world,
            "nvforever:api/rpg-economy@0.2.0": nvforever_codemod::v02::rpg_economy,
            "nvforever:api/status-effects@0.2.0": nvforever_codemod::v02::status_effects,
            "nvforever:api/vehicles@0.2.0": nvforever_codemod::v02::vehicles,
            "nvforever:api/coop-net@0.3.0": nvforever_codemod::v03::coop_net,
            "nvforever:api/world-builder@0.3.0": nvforever_codemod::v03::world_builder,
            "nvforever:api/render-fx@0.3.0": nvforever_codemod::v03::render_fx,
            "nvforever:api/mod-interop@0.3.0": nvforever_codemod::v03::mod_interop,
            "nvforever:api/anim-ik@0.3.0": nvforever_codemod::v03::anim_ik,
            "nvforever:api/ui-menus@0.3.0": nvforever_codemod::v03::ui_menus,
            "nvforever:api/world-sim@0.3.0": nvforever_codemod::v03::world_sim,
            "nvforever:api/events-v03@0.3.0": nvforever_codemod::v03::events_v03,
        },
    });
}

use bindings::{CallCtx, Event, Guest, Hook, Value};

const LIFECYCLE_EXPORTS: &[&str] = &[
    "onInit",
    "onEvent",
    "onEventV02",
    "onEventV03",
    "onInteropCall",
    "onPreDamage",
    "onDialogueChoice",
    "onCall",
    "onHook",
    "onConfigChanged",
    "onShutdown",
];

fn is_v02_or_newer() -> bool {
    matches!(nvforever_codemod::codemod::api_version().as_str(), "0.2" | "0.3")
}

fn is_v03() -> bool {
    nvforever_codemod::codemod::api_version() == "0.3"
}

/// Bounded QuickJS heap (Wasmtime StoreLimits enforces each mod's manifest memory-mb).
const JS_MAX_MEMORY_BYTES: usize = 240 * 1024 * 1024;
/// Bounded JS call stack to avoid overflowing Wasm linear stack.
const JS_MAX_STACK_BYTES: usize = 512 * 1024;

enum CompiledChunk {
    Script(Persistent<JsValue<'static>>),
    Module(String, Vec<u8>),
}

struct ScriptHost {
    _runtime: Runtime,
    context: Context,
    chunks: Vec<(String, CompiledChunk)>,
}

thread_local! {
    static HOST: RefCell<Option<ScriptHost>> = const { RefCell::new(None) };
}

fn format_caught(err: CaughtError<'_>) -> String {
    match err {
        CaughtError::Error(e) => e.to_string(),
        CaughtError::Exception(ex) => {
            if let Some(msg) = ex.message() {
                if let Ok(code) = ex.as_object().get::<_, String>("code") {
                    if !code.is_empty() && !msg.contains(&code) {
                        return format!("{code}: {msg}");
                    }
                }
                msg
            } else {
                ex.to_string()
            }
        }
        CaughtError::Value(val) => {
            if let Some(s) = val.as_string().and_then(|s| s.to_string().ok()) {
                s
            } else {
                format!("{val:?}")
            }
        }
    }
}

fn compile_classic_script<'js>(
    ctx: &Ctx<'js>,
    name: &str,
    bytes: &[u8],
) -> Result<JsValue<'js>, String> {
    let source = std::str::from_utf8(bytes).map_err(|e| format!("{name}: {e}"))?;
    let c_src = CString::new(source).map_err(|_| format!("{name}: script contains NUL byte"))?;
    let c_name = CString::new(name).map_err(|_| format!("{name}: invalid script filename"))?;
    let raw = unsafe {
        qjs::JS_Eval(
            ctx.as_raw().as_ptr(),
            c_src.as_ptr(),
            source.len() as _,
            c_name.as_ptr(),
            (qjs::JS_EVAL_TYPE_GLOBAL | qjs::JS_EVAL_FLAG_COMPILE_ONLY) as i32,
        )
    };
    let val = unsafe { JsValue::from_raw(ctx.clone(), raw) };
    if val.is_exception() {
        let caught = CaughtError::from_error(ctx, rquickjs::Error::Exception);
        return Err(format!("{name}: {}", format_caught(caught)));
    }
    Ok(val)
}

fn eval_compiled_script<'js>(ctx: &Ctx<'js>, name: &str, func_val: JsValue<'js>) -> Result<(), String> {
    let raw_res = unsafe {
        let dup = qjs::JS_DupValue(ctx.as_raw().as_ptr(), func_val.as_raw());
        qjs::JS_EvalFunction(ctx.as_raw().as_ptr(), dup)
    };
    let res = unsafe { JsValue::from_raw(ctx.clone(), raw_res) };
    if res.is_exception() {
        let caught = CaughtError::from_error(ctx, rquickjs::Error::Exception);
        return Err(format!("{name}: {}", format_caught(caught)));
    }
    Ok(())
}

impl ScriptHost {
    fn prepare(files: Vec<(String, Vec<u8>)>) -> Result<Self, String> {
        let runtime = Runtime::new().map_err(|e| e.to_string())?;
        runtime.set_memory_limit(JS_MAX_MEMORY_BYTES);
        runtime.set_max_stack_size(JS_MAX_STACK_BYTES);
        let context = Context::full(&runtime).map_err(|e| e.to_string())?;
        let is_v02 = is_v02_or_newer();
        let is_v03 = is_v03();

        let chunks = context.with(|ctx| -> Result<Vec<(String, CompiledChunk)>, String> {
            let nv = api::install(&ctx)
                .catch(&ctx)
                .map_err(format_caught)?;
            if is_v02 {
                api_v02::install(&ctx, &nv)
                    .catch(&ctx)
                    .map_err(format_caught)?;
            }
            if is_v03 {
                api_v03::install(&ctx, &nv)
                    .catch(&ctx)
                    .map_err(format_caught)?;
            }
            api::freeze_api(&ctx, &nv)
                .catch(&ctx)
                .map_err(format_caught)?;

            let mut compiled = Vec::with_capacity(files.len());
            for (name, bytes) in files {
                let is_module = name
                    .rsplit_once('.')
                    .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("mjs"));
                if is_module {
                    // Validate ES module syntax at prepare time without executing it.
                    let source = std::str::from_utf8(&bytes).map_err(|e| format!("{name}: {e}"))?;
                    let _ = Module::declare(ctx.clone(), name.as_str(), source)
                        .catch(&ctx)
                        .map_err(|e| format!("{name}: {}", format_caught(e)))?;
                    compiled.push((name.clone(), CompiledChunk::Module(name, bytes)));
                } else {
                    let val = compile_classic_script(&ctx, &name, &bytes)?;
                    let persistent = Persistent::save(&ctx, val);
                    compiled.push((name, CompiledChunk::Script(persistent)));
                }
            }
            Ok(compiled)
        })?;

        Ok(Self {
            _runtime: runtime,
            context,
            chunks,
        })
    }

    fn init(&mut self) -> Result<(), String> {
        let chunks = std::mem::take(&mut self.chunks);
        self.context.with(|ctx| -> Result<(), String> {
            for (name, chunk) in chunks {
                match chunk {
                    CompiledChunk::Script(persistent) => {
                        let val = persistent
                            .restore(&ctx)
                            .catch(&ctx)
                            .map_err(|e| format!("{name}: {}", format_caught(e)))?;
                        eval_compiled_script(&ctx, &name, val)?;
                    }
                    CompiledChunk::Module(mod_name, bytes) => {
                        let source =
                            std::str::from_utf8(&bytes).map_err(|e| format!("{name}: {e}"))?;
                        let declared = Module::declare(ctx.clone(), mod_name.as_str(), source)
                            .catch(&ctx)
                            .map_err(|e| format!("{name}: {}", format_caught(e)))?;
                        let (evaluated, promise) = declared
                            .eval()
                            .catch(&ctx)
                            .map_err(|e| format!("{name}: {}", format_caught(e)))?;
                        let _ = promise
                            .finish::<JsValue>()
                            .catch(&ctx)
                            .map_err(|e| format!("{name}: {}", format_caught(e)))?;
                        if let Ok(ns) = evaluated.namespace() {
                            let globals = ctx.globals();
                            let is_v02 = is_v02_or_newer();
                            let is_v03 = is_v03();
                            for &cb in LIFECYCLE_EXPORTS {
                                if (cb == "onShutdown"
                                    || cb == "onEventV02"
                                    || cb == "onPreDamage"
                                    || cb == "onDialogueChoice")
                                    && !is_v02
                                {
                                    continue;
                                }
                                if (cb == "onEventV03" || cb == "onInteropCall") && !is_v03 {
                                    continue;
                                }
                                if let Ok(val) = ns.get::<_, JsValue>(cb) {
                                    if val.is_function() {
                                        let _ = globals.set(cb, val);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Ok(())
        })?;
        self.callback("onInit", |_| Ok(Vec::new()), |_, _| Ok(()))
    }

    fn callback<R>(
        &mut self,
        name: &'static str,
        args: impl for<'js> FnOnce(&Ctx<'js>) -> rquickjs::Result<Vec<JsValue<'js>>>,
        result: impl for<'js> FnOnce(&Ctx<'js>, JsValue<'js>) -> rquickjs::Result<R>,
    ) -> Result<R, String> {
        self.context.with(|ctx| {
            let globals: Object = ctx.globals();
            let cb_val: JsValue = globals.get(name).catch(&ctx).map_err(format_caught)?;
            let output = if cb_val.is_undefined() || cb_val.is_null() {
                JsValue::new_undefined(ctx.clone())
            } else if let Some(func) = cb_val.into_function() {
                let call_args = args(&ctx).catch(&ctx).map_err(format_caught)?;
                call_function_with_vec(&ctx, &func, call_args)
                    .catch(&ctx)
                    .map_err(format_caught)?
            } else {
                return Err(format!("{name} must be a function"));
            };
            result(&ctx, output).catch(&ctx).map_err(format_caught)
        })
    }
}

fn call_function_with_vec<'js>(
    ctx: &Ctx<'js>,
    func: &Function<'js>,
    args: Vec<JsValue<'js>>,
) -> rquickjs::Result<JsValue<'js>> {
    use rquickjs::function::Args;
    let mut js_args = Args::new(ctx.clone(), args.len());
    for arg in args {
        js_args.push_arg(arg)?;
    }
    func.call_arg(js_args)
}

fn with_host<R>(f: impl FnOnce(&mut ScriptHost) -> Result<R, String>) -> Result<R, String> {
    HOST.with_borrow_mut(|host| f(host.as_mut().ok_or("scripts were not prepared")?))
}

fn log_error(result: Result<(), String>) {
    if let Err(error) = result {
        nvforever_codemod::log::write(nvforever_codemod::log::Level::Warn, &error);
    }
}

struct GuestHost;

impl Guest for GuestHost {
    fn prepare_scripts(files: Vec<(String, Vec<u8>)>) -> Result<(), String> {
        let script_host = ScriptHost::prepare(files)?;
        HOST.set(Some(script_host));
        Ok(())
    }

    fn init() -> Result<(), String> {
        with_host(ScriptHost::init)
    }

    fn on_event(event: Event) {
        log_error(with_host(|host| {
            host.callback("onEvent", |ctx| payload::event(ctx, event), |_, _| Ok(()))
        }));
    }

    fn on_event_v02(event: nvforever_codemod::v02::EventV02) {
        if is_v02_or_newer() {
            log_error(with_host(|host| {
                host.callback(
                    "onEventV02",
                    |ctx| api_v02::event_v02_args(ctx, event),
                    |_, _| Ok(()),
                )
            }));
        }
    }

    fn on_event_v03(event: nvforever_codemod::v03::EventV03) {
        if is_v03() {
            log_error(with_host(|host| {
                host.callback(
                    "onEventV03",
                    |ctx| api_v03::event_v03_args(ctx, event),
                    |_, _| Ok(()),
                )
            }));
        }
    }

    fn on_interop_call(
        caller_mod_id: String,
        fn_name: String,
        payload: Vec<u8>,
    ) -> Result<Vec<u8>, nvforever_codemod::types::Error> {
        if !is_v03() {
            return Err(nvforever_codemod::types::Error {
                code: nvforever_codemod::types::ErrorCode::Denied,
                message: "onInteropCall requires api = \"0.3\"".into(),
            });
        }
        match with_host(|host| {
            host.context.with(|ctx| {
                api_v03::invoke_interop_call(&ctx, &caller_mod_id, &fn_name, &payload)
                    .catch(&ctx)
                    .map_err(format_caught)
            })
        }) {
            Ok(Ok(bytes)) => Ok(bytes),
            Ok(Err(err)) => Err(err),
            Err(msg) => Err(nvforever_codemod::types::Error {
                code: nvforever_codemod::types::ErrorCode::Failed,
                message: msg,
            }),
        }
    }

    fn on_pre_damage(
        event: nvforever_codemod::v02::PreDamageEvent,
    ) -> nvforever_codemod::v02::DamageDecision {
        let pass = nvforever_codemod::v02::DamageDecision {
            scale: 1.0,
            flat_delta: 0.0,
            cancel: false,
            reflect_to_attacker: 0.0,
        };
        if !is_v02_or_newer() {
            return pass;
        }
        match with_host(|host| {
            host.context.with(|ctx| {
                api_v02::invoke_pre_damage(&ctx, event)
                    .catch(&ctx)
                    .map_err(format_caught)
            })
        }) {
            Ok(decision) => decision,
            Err(error) => {
                log_error(Err(error));
                pass
            }
        }
    }

    fn on_dialogue_choice(
        event: nvforever_codemod::v02::DialogueChoiceEvent,
    ) -> nvforever_codemod::v02::DialogueResponse {
        let close = nvforever_codemod::v02::DialogueResponse {
            next_node_id: String::new(),
            text: String::new(),
            choices: Vec::new(),
            close: true,
            audio_asset: None,
            duration_secs: 0.0,
        };
        if !is_v02_or_newer() {
            return close;
        }
        match with_host(|host| {
            host.context.with(|ctx| {
                api_v02::invoke_dialogue_choice(&ctx, event)
                    .catch(&ctx)
                    .map_err(format_caught)
            })
        }) {
            Ok(resp) => resp,
            Err(error) => {
                log_error(Err(error));
                close
            }
        }
    }

    fn call_function(id: u32, args: Vec<Value>, ctx: CallCtx) -> Result<Value, String> {
        with_host(|host| {
            host.callback(
                "onCall",
                |js| payload::call(js, id, args, ctx),
                payload::script_value,
            )
        })
    }

    fn on_hook(kind: Hook, input: Vec<u8>) -> Vec<u8> {
        match with_host(|host| {
            host.callback(
                "onHook",
                |ctx| payload::hook(ctx, kind, &input),
                |ctx, value| {
                    if value.is_undefined() || value.is_null() {
                        return Ok(Vec::new());
                    }
                    let number = value.as_number().ok_or_else(|| {
                        rquickjs::Exception::throw_type(ctx, "onHook expects a number or null")
                    })?;
                    Ok(nvforever_codemod::HookOutput::with_value(kind, number)
                        .encode_for(kind)
                        .map_or_else(Vec::new, |bytes| bytes.to_vec()))
                },
            )
        }) {
            Ok(bytes) => bytes,
            Err(error) => {
                log_error(Err(error));
                Vec::new()
            }
        }
    }

    fn on_config_changed(key: String) {
        log_error(with_host(|host| {
            host.callback(
                "onConfigChanged",
                |ctx| Ok(vec![rquickjs::String::from_str(ctx.clone(), &key)?.into_value()]),
                |_, _| Ok(()),
            )
        }));
    }

    fn on_visual_tick(_: f32) {}

    fn on_shutdown() {
        if is_v02_or_newer() {
            log_error(with_host(|host| {
                host.callback("onShutdown", |_| Ok(Vec::new()), |_, _| Ok(()))
            }));
        }
        HOST.set(None);
    }

    fn eval_repl(source: String) -> Result<String, String> {
        HOST.with_borrow_mut(|slot| {
            if slot.is_none() {
                *slot = Some(ScriptHost::prepare(Vec::new())?);
            }
            let host = slot.as_mut().expect("repl host initialized");
            // Bounded QuickJS interrupt handler so infinite loops unwind cleanly
            // without trapping Wasmtime or retiring a live targeted mod.
            // QuickJS invokes its interrupt handler every 10,000 bytecode ops.
            // Normal REPL snippets never reach 10,000 ops; interrupting on the very
            // first callback unwinds infinite loops cleanly inside QuickJS before
            // Wasmtime's 500,000 fuel outer safety backstop.
            let tripped = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let tripped_cb = std::sync::Arc::clone(&tripped);
            host._runtime.set_interrupt_handler(Some(Box::new(move || {
                tripped_cb.store(true, std::sync::atomic::Ordering::Relaxed);
                true
            })));
            let result = host.context.with(|ctx| {
                let value: JsValue<'_> = ctx
                    .eval(source.as_bytes())
                    .catch(&ctx)
                    .map_err(format_caught)?;
                Ok(truncate_repl_str(format_js_repl_value(&ctx, value)))
            });
            host._runtime.set_interrupt_handler(None);
            if tripped.load(std::sync::atomic::Ordering::Relaxed) {
                return Err("REPL execution limit exceeded".into());
            }
            result
        })
    }
}

fn format_js_repl_value<'js>(ctx: &Ctx<'js>, val: JsValue<'js>) -> String {
    if val.is_undefined() {
        return "undefined".into();
    }
    if val.is_null() {
        return "null".into();
    }
    if let Some(b) = val.as_bool() {
        return b.to_string();
    }
    if let Some(n) = val.as_number() {
        if n.fract() == 0.0 && n.abs() < 1e15 {
            return format!("{:.0}", n);
        }
        return format!("{n}");
    }
    if let Some(s) = val.as_string().and_then(|s| s.to_string().ok()) {
        return format!("{s:?}");
    }
    if let Ok(Some(json)) = ctx.json_stringify(val.clone()) {
        if let Ok(s) = json.to_string() {
            return s;
        }
    }
    format!("{val:?}")
}

fn truncate_repl_str(mut s: String) -> String {
    const MAX: usize = 4096;
    if s.len() <= MAX {
        return s;
    }
    let suffix = "... [truncated]";
    let mut end = MAX.saturating_sub(suffix.len()).min(s.len());
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s.truncate(end);
    s.push_str(suffix);
    s
}

bindings::export!(GuestHost with_types_in bindings);

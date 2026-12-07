// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::payload;
use nvforever_codemod::{
    actors, config, events, globals, hooks, inventory, log, quests, random, script, storage, types,
    ui,
};
use rquickjs::{
    function::Opt, Array, Ctx, Error, Exception, Function, Object, Result, Value,
};

pub fn error_code_str(code: types::ErrorCode) -> &'static str {
    match code {
        types::ErrorCode::NotFound => "not-found",
        types::ErrorCode::WrongType => "wrong-type",
        types::ErrorCode::NotLoaded => "not-loaded",
        types::ErrorCode::InvalidArg => "invalid-arg",
        types::ErrorCode::Denied => "denied",
        types::ErrorCode::WrongStage => "wrong-stage",
        types::ErrorCode::Failed => "failed",
    }
}

pub fn throw_host_error(ctx: &Ctx<'_>, error: types::Error) -> Error {
    let msg = format!("{:?}: {}", error.code, error.message);
    throw_coded_error(ctx, error_code_str(error.code), &msg)
}

pub fn throw_coded_error(ctx: &Ctx<'_>, code: &str, message: &str) -> Error {
    if let Ok(ex) = Exception::from_message(ctx.clone(), message) {
        let _ = ex.as_object().set("code", code);
        return ctx.throw(ex.into_value());
    }
    Exception::throw_message(ctx, message)
}

fn host<T>(ctx: &Ctx<'_>, result: std::result::Result<T, types::Error>) -> Result<T> {
    result.map_err(|e| throw_host_error(ctx, e))
}

fn freeze_obj<'js>(ctx: &Ctx<'js>, obj: &Object<'js>) -> Result<()> {
    let object_ctor: Object = ctx.globals().get("Object")?;
    let freeze: Function = object_ctor.get("freeze")?;
    freeze.call::<_, Value>((obj.clone(),))?;
    Ok(())
}

pub fn freeze_api<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    for entry in nv.props::<String, Value>() {
        let (_, val) = entry?;
        if let Some(sub) = val.into_object() {
            freeze_obj(ctx, &sub)?;
        }
    }
    freeze_obj(ctx, nv)?;
    Ok(())
}

pub fn install<'js>(ctx: &Ctx<'js>) -> Result<Object<'js>> {
    let globals_obj = ctx.globals();

    // Route Math.random() through the deterministic host gameplay RNG.
    if let Ok(math) = globals_obj.get::<_, Object>("Math") {
        math.set(
            "random",
            Function::new(ctx.clone(), || f64::from(random::next_f32()))?,
        )?;
    }

    let nv = Object::new(ctx.clone())?;

    let log_obj = Object::new(ctx.clone())?;
    log_obj.set(
        "trace",
        Function::new(ctx.clone(), |msg: String| {
            log::write(log::Level::Trace, &msg);
        })?,
    )?;
    log_obj.set(
        "debug",
        Function::new(ctx.clone(), |msg: String| {
            log::write(log::Level::Debug, &msg);
        })?,
    )?;
    log_obj.set(
        "info",
        Function::new(ctx.clone(), |msg: String| {
            log::write(log::Level::Info, &msg);
        })?,
    )?;
    log_obj.set(
        "warn",
        Function::new(ctx.clone(), |msg: String| {
            log::write(log::Level::Warn, &msg);
        })?,
    )?;
    log_obj.set(
        "error",
        Function::new(ctx.clone(), |msg: String| {
            log::write(log::Level::Error, &msg);
        })?,
    )?;
    nv.set("log", log_obj)?;

    let random_obj = Object::new(ctx.clone())?;
    random_obj.set("nextU32", Function::new(ctx.clone(), random::next_u32)?)?;
    random_obj.set(
        "nextF32",
        Function::new(ctx.clone(), || f64::from(random::next_f32()))?,
    )?;
    nv.set("random", random_obj)?;

    let storage_obj = Object::new(ctx.clone())?;
    storage_obj.set(
        "get",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, key: String| -> Result<Option<String>> {
            match storage::get(&key) {
                Some(bytes) => {
                    let s = String::from_utf8(bytes)
                        .map_err(|e| Exception::throw_message(&ctx, &e.to_string()))?;
                    Ok(Some(s))
                }
                None => Ok(None),
            }
        })?,
    )?;
    storage_obj.set(
        "set",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, key: String, value: String| -> Result<()> {
                host(&ctx, storage::set(&key, value.as_bytes()))
            },
        )?,
    )?;
    storage_obj.set(
        "remove",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, key: String| -> Result<()> {
            host(&ctx, storage::remove(&key))
        })?,
    )?;
    nv.set("storage", storage_obj)?;

    let config_obj = Object::new(ctx.clone())?;
    config_obj.set(
        "getInt",
        Function::new(ctx.clone(), |key: String| config::get_int(&key))?,
    )?;
    config_obj.set(
        "getFloat",
        Function::new(ctx.clone(), |key: String| config::get_float(&key))?,
    )?;
    config_obj.set(
        "getBool",
        Function::new(ctx.clone(), |key: String| config::get_bool(&key))?,
    )?;
    config_obj.set(
        "getText",
        Function::new(ctx.clone(), |key: String| config::get_text(&key))?,
    )?;
    nv.set("config", config_obj)?;

    let script_obj = Object::new(ctx.clone())?;
    script_obj.set(
        "registerFunction",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, name: String, params: Array<'_>, returns: String| -> Result<u32> {
                let parsed_params = parameters(&ctx, &params)?;
                let ret_kind = param_type(&ctx, &returns)?;
                host(&ctx, script::register(&name, &parsed_params, ret_kind))
            },
        )?,
    )?;
    fn script_call<'js>(
        ctx: Ctx<'js>,
        name: String,
        on_ref: Opt<Option<u32>>,
        args_arr: Opt<Option<Array<'js>>>,
    ) -> Result<Value<'js>> {
        let mut args = Vec::new();
        if let Some(arr) = args_arr.0.flatten() {
            if arr.len() > 16 {
                return Err(Exception::throw_message(
                    &ctx,
                    "too many script.call arguments",
                ));
            }
            for item in arr.iter::<Value<'js>>() {
                args.push(payload::script_value(&ctx, item?)?);
            }
        }
        let out = host(&ctx, script::call(&name, on_ref.0.flatten(), &args))?;
        payload::js_value(&ctx, out)
    }
    if nvforever_codemod::codemod::api_version() == "0.2" {
        script_obj.set("call", Function::new(ctx.clone(), script_call)?)?;
    }
    nv.set("script", script_obj)?;

    let events_obj = Object::new(ctx.clone())?;
    events_obj.set(
        "subscribe",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, kind: String, subject: Opt<u32>, form: Opt<u32>| -> Result<()> {
                let filter = payload::filter(&ctx, &kind, subject.0, form.0)?;
                host(&ctx, events::subscribe(filter))
            },
        )?,
    )?;
    events_obj.set(
        "unsubscribe",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, kind: String, subject: Opt<u32>, form: Opt<u32>| -> Result<()> {
                let filter = payload::filter(&ctx, &kind, subject.0, form.0)?;
                host(&ctx, events::unsubscribe(filter))
            },
        )?,
    )?;
    nv.set("events", events_obj)?;

    let hooks_obj = Object::new(ctx.clone())?;
    hooks_obj.set(
        "register",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, kind: String| -> Result<()> {
            let hk = payload::hook_kind(&ctx, &kind)?;
            host(&ctx, hooks::register(hk))
        })?,
    )?;
    nv.set("hooks", hooks_obj)?;

    let ui_obj = Object::new(ctx.clone())?;
    ui_obj.set(
        "showMessage",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, message: String| -> Result<()> {
            host(&ctx, ui::show_message(&message))
        })?,
    )?;
    nv.set("ui", ui_obj)?;

    install_game(ctx, &nv)?;
    globals_obj.set("nvforever", nv.clone())?;
    Ok(nv)
}

fn install_game<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    let globals_obj = Object::new(ctx.clone())?;
    globals_obj.set(
        "get",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, id: u32| -> Result<f64> {
            host(&ctx, globals::get(id)).map(f64::from)
        })?,
    )?;
    globals_obj.set(
        "set",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, id: u32, value: f64| -> Result<()> {
            host(&ctx, globals::set(id, value as f32))
        })?,
    )?;
    nv.set("globals", globals_obj)?;

    let quests_obj = Object::new(ctx.clone())?;
    quests_obj.set(
        "stage",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, id: u32| -> Result<u16> {
            host(&ctx, quests::stage(id))
        })?,
    )?;
    quests_obj.set(
        "isStageDone",
        Function::new(ctx.clone(), |id: u32, stage: u16| quests::is_stage_done(id, stage))?,
    )?;
    quests_obj.set(
        "isRunning",
        Function::new(ctx.clone(), |id: u32| quests::is_running(id))?,
    )?;
    fn quest_variable<'js>(ctx: Ctx<'js>, id: u32, name: String) -> Result<Value<'js>> {
        let val = host(&ctx, quests::variable(id, &name))?;
        payload::js_value(&ctx, val)
    }
    quests_obj.set("variable", Function::new(ctx.clone(), quest_variable)?)?;
    quests_obj.set(
        "setStage",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, id: u32, stage: u16| -> Result<()> {
            host(&ctx, quests::set_stage(id, stage))
        })?,
    )?;
    quests_obj.set(
        "setVariable",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, id: u32, name: String, value: Value<'_>| -> Result<()> {
                let val = payload::script_value(&ctx, value)?;
                host(&ctx, quests::set_variable(id, &name, &val))
            },
        )?,
    )?;
    quests_obj.set(
        "start",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, id: u32| -> Result<()> {
            host(&ctx, quests::start(id))
        })?,
    )?;
    quests_obj.set(
        "stop",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, id: u32| -> Result<()> {
            host(&ctx, quests::stop(id))
        })?,
    )?;
    nv.set("quests", quests_obj)?;

    let actors_obj = Object::new(ctx.clone())?;
    actors_obj.set(
        "getAv",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, id: u32, av: String| -> Result<f64> {
            host(&ctx, actors::get_av(id, &av))
        })?,
    )?;
    actors_obj.set(
        "getBaseAv",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, id: u32, av: String| -> Result<f64> {
            host(&ctx, actors::get_base_av(id, &av))
        })?,
    )?;
    actors_obj.set(
        "isDead",
        Function::new(ctx.clone(), |id: u32| actors::is_dead(id))?,
    )?;
    actors_obj.set(
        "level",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, id: u32| -> Result<u16> {
            host(&ctx, actors::level(id))
        })?,
    )?;
    actors_obj.set(
        "race",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, id: u32| -> Result<u32> {
            host(&ctx, actors::race(id))
        })?,
    )?;
    actors_obj.set(
        "isFemale",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, id: u32| -> Result<bool> {
            host(&ctx, actors::is_female(id))
        })?,
    )?;
    actors_obj.set(
        "factionRank",
        Function::new(ctx.clone(), |id: u32, faction: u32| actors::faction_rank(id, faction))?,
    )?;
    actors_obj.set(
        "equipped",
        Function::new(ctx.clone(), |id: u32| actors::equipped(id))?,
    )?;
    actors_obj.set(
        "inCombat",
        Function::new(ctx.clone(), |id: u32| actors::in_combat(id))?,
    )?;
    actors_obj.set(
        "combatTarget",
        Function::new(ctx.clone(), |id: u32| actors::combat_target(id))?,
    )?;
    actors_obj.set(
        "setAv",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, id: u32, av: String, value: f64| -> Result<()> {
                host(&ctx, actors::set_av(id, &av, value))
            },
        )?,
    )?;
    actors_obj.set(
        "modAv",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, id: u32, av: String, delta: f64| -> Result<()> {
                host(&ctx, actors::mod_av(id, &av, delta))
            },
        )?,
    )?;
    actors_obj.set(
        "damageAv",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, id: u32, av: String, value: f64| -> Result<()> {
                host(&ctx, actors::damage_av(id, &av, value))
            },
        )?,
    )?;
    actors_obj.set(
        "restoreAv",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, id: u32, av: String, value: f64| -> Result<()> {
                host(&ctx, actors::restore_av(id, &av, value))
            },
        )?,
    )?;
    actors_obj.set(
        "equip",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, id: u32, item: u32, silent: Opt<bool>| -> Result<()> {
                host(&ctx, actors::equip(id, item, silent.0.unwrap_or(false)))
            },
        )?,
    )?;
    actors_obj.set(
        "unequip",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, id: u32, item: u32, silent: Opt<bool>| -> Result<()> {
                host(&ctx, actors::unequip(id, item, silent.0.unwrap_or(false)))
            },
        )?,
    )?;
    actors_obj.set(
        "kill",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, id: u32, killer: Opt<u32>| -> Result<()> {
                host(&ctx, actors::kill(id, killer.0))
            },
        )?,
    )?;
    actors_obj.set(
        "startCombat",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, id: u32, target: u32| -> Result<()> {
                host(&ctx, actors::start_combat(id, target))
            },
        )?,
    )?;
    nv.set("actors", actors_obj)?;

    let inv_obj = Object::new(ctx.clone())?;
    inv_obj.set(
        "count",
        Function::new(ctx.clone(), |holder: u32, item: u32| inventory::count(holder, item))?,
    )?;
    fn inventory_items<'js>(ctx: Ctx<'js>, holder: u32) -> Result<Array<'js>> {
        let list = Array::new(ctx.clone())?;
        for (index, stack) in inventory::items(holder).into_iter().enumerate() {
            let entry = Object::new(ctx.clone())?;
            entry.set("item", stack.item)?;
            entry.set("count", stack.count)?;
            list.set(index, entry)?;
        }
        Ok(list)
    }
    inv_obj.set("items", Function::new(ctx.clone(), inventory_items)?)?;
    inv_obj.set(
        "add",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, holder: u32, item: u32, count: i32, silent: Opt<bool>| -> Result<()> {
                host(
                    &ctx,
                    inventory::add(holder, item, count, silent.0.unwrap_or(false)),
                )
            },
        )?,
    )?;
    inv_obj.set(
        "remove",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, holder: u32, item: u32, count: i32, silent: Opt<bool>| -> Result<()> {
                host(
                    &ctx,
                    inventory::remove(holder, item, count, silent.0.unwrap_or(false)),
                )
            },
        )?,
    )?;
    nv.set("inventory", inv_obj)?;

    let forms_obj = Object::new(ctx.clone())?;
    forms_obj.set(
        "resolve",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, plugin: String, local_id: u32| -> Result<u32> {
                host(&ctx, nvforever_codemod::forms::resolve(&plugin, local_id))
            },
        )?,
    )?;
    forms_obj.set(
        "byEditorId",
        Function::new(ctx.clone(), |name: String| {
            nvforever_codemod::forms::by_editor_id(&name)
        })?,
    )?;
    fn forms_value<'js>(ctx: Ctx<'js>, id: u32) -> Result<Value<'js>> {
        payload::js_value(&ctx, types::Value::Form(id))
    }
    forms_obj.set("value", Function::new(ctx.clone(), forms_value)?)?;
    nv.set("forms", forms_obj)?;

    Ok(())
}

fn param_type(ctx: &Ctx<'_>, name: &str) -> Result<script::ParamType> {
    use script::ParamType::*;
    Ok(match name {
        "int" => Int,
        "number" => Number,
        "form" => Form,
        "ref" => Ref,
        "text" => Text,
        "actor-value" => ActorValue,
        "any" => Any,
        _ => {
            return Err(Exception::throw_type(
                ctx,
                &format!("unknown parameter type {name:?}"),
            ))
        }
    })
}

fn parameters(ctx: &Ctx<'_>, params: &Array<'_>) -> Result<Vec<script::Param>> {
    let len = params.len();
    if len > 16 {
        return Err(Exception::throw_range(ctx, "too many function parameters"));
    }
    let mut out = Vec::with_capacity(len);
    for index in 0..len {
        let param: Object = params.get(index)?;
        let name: String = param.get("name")?;
        let kind: String = param.get("kind")?;
        let optional: Option<bool> = param.get("optional").ok().flatten();
        out.push(script::Param {
            name,
            kind: param_type(ctx, &kind)?,
            optional: optional.unwrap_or(false),
        });
    }
    Ok(out)
}

// SPDX-License-Identifier: MIT OR Apache-2.0
use nvforever_codemod::{events, script::CallCtx, Hook, HookInput, Value};
use rquickjs::{Array, Ctx, Exception, IntoJs, Object, Result, Value as JsValue};

macro_rules! names {
    ($kind:ty, $name_fn:ident, $parse_fn:ident, {$($variant:ident => $name:literal),+ $(,)?}) => {
        fn $name_fn(kind: $kind) -> &'static str {
            match kind { $(<$kind>::$variant => $name,)+ }
        }

        pub fn $parse_fn(ctx: &Ctx<'_>, name: &str) -> Result<$kind> {
            match name {
                $($name => Ok(<$kind>::$variant),)+
                _ => Err(Exception::throw_range(ctx, &format!("unknown {} {name:?}", stringify!($kind)))),
            }
        }
    };
}

names!(events::Kind, event_name, event_kind, {
    GameLoaded => "game-loaded", NewGame => "new-game", BeforeSave => "before-save",
    CellAttached => "cell-attached", CellDetached => "cell-detached", Load3d => "load-3d",
    Unload3d => "unload-3d", Equip => "equip", Unequip => "unequip", ItemAdded => "item-added",
    ItemRemoved => "item-removed", Hit => "hit", Death => "death", Activate => "activate",
    CombatStart => "combat-start", CombatEnd => "combat-end", QuestStage => "quest-stage",
    MenuOpen => "menu-open", MenuClose => "menu-close", MessageBoxAnswer => "message-box-answer",
    Tick => "tick",
});

names!(Hook, hook_name, hook_kind, {
    Damage => "damage", HitChance => "hit-chance", BarterPrice => "barter-price",
    XpReward => "xp-reward", LootRoll => "loot-roll", FallDamage => "fall-damage",
});

pub fn filter(
    ctx: &Ctx<'_>,
    name: &str,
    subject: Option<u32>,
    form: Option<u32>,
) -> Result<events::Filter> {
    Ok(events::Filter {
        kind: event_kind(ctx, name)?,
        subject,
        form,
    })
}

pub fn js_value<'js>(ctx: &Ctx<'js>, value: Value) -> Result<JsValue<'js>> {
    match value {
        Value::None => Ok(JsValue::new_null(ctx.clone())),
        Value::Int(n) => n.into_js(ctx),
        Value::Number(n) => n.into_js(ctx),
        Value::Form(id) => {
            let obj = Object::new(ctx.clone())?;
            obj.set("form", id)?;
            Ok(obj.into_value())
        }
        Value::Text(s) => s.into_js(ctx),
    }
}

pub fn script_value(ctx: &Ctx<'_>, value: JsValue<'_>) -> Result<Value> {
    if value.is_undefined() || value.is_null() {
        return Ok(Value::None);
    }
    if let Some(n) = value.as_int() {
        return Ok(Value::Int(n));
    }
    if let Some(n) = value.as_number() {
        if !n.is_finite() {
            return Err(Exception::throw_type(ctx, "expected a finite number"));
        }
        if n.fract() == 0.0 && n >= f64::from(i32::MIN) && n <= f64::from(i32::MAX) {
            return Ok(Value::Int(n as i32));
        }
        return Ok(Value::Number(n));
    }
    if let Some(s) = value.as_string() {
        return Ok(Value::Text(s.to_string()?));
    }
    if let Some(obj) = value.as_object() {
        let id: u32 = obj.get("form")?;
        return Ok(Value::Form(id));
    }
    Err(Exception::throw_type(
        ctx,
        "expected null, undefined, a finite number, string, or { form: id }",
    ))
}

pub fn call<'js>(
    ctx: &Ctx<'js>,
    id: u32,
    args: Vec<Value>,
    call_ctx: CallCtx,
) -> Result<Vec<JsValue<'js>>> {
    let values = Array::new(ctx.clone())?;
    for (index, arg) in args.into_iter().enumerate() {
        values.set(index, js_value(ctx, arg)?)?;
    }
    let info = Object::new(ctx.clone())?;
    if let Some(r) = call_ctx.calling_ref {
        info.set("callingRef", r)?;
    }
    if let Some(r) = call_ctx.self_ref {
        info.set("selfRef", r)?;
    }
    info.set("unit", call_ctx.unit)?;
    Ok(vec![
        id.into_js(ctx)?,
        values.into_value(),
        info.into_value(),
    ])
}

pub fn event<'js>(ctx: &Ctx<'js>, event: events::Event) -> Result<Vec<JsValue<'js>>> {
    use events::{Event as E, Kind as K};

    let data = Object::new(ctx.clone())?;
    let kind = match event {
        E::GameLoaded => K::GameLoaded,
        E::NewGame => K::NewGame,
        E::BeforeSave => K::BeforeSave,
        E::Cell((kind, cell)) => {
            data.set("cell", cell)?;
            kind
        }
        E::Load3d(reference) | E::Unload3d(reference) => {
            data.set("reference", reference)?;
            if matches!(event, E::Load3d(_)) {
                K::Load3d
            } else {
                K::Unload3d
            }
        }
        E::Equip(ref item) | E::Unequip(ref item) => {
            data.set("actor", item.actor)?;
            data.set("item", item.item)?;
            if matches!(event, E::Equip(_)) {
                K::Equip
            } else {
                K::Unequip
            }
        }
        E::Item(info) => {
            data.set("holder", info.holder)?;
            data.set("item", info.item)?;
            data.set("count", info.count)?;
            if let Some(from) = info.from {
                data.set("from", from)?;
            }
            if info.count < 0 {
                K::ItemRemoved
            } else {
                K::ItemAdded
            }
        }
        E::Hit(info) => {
            data.set("target", info.target)?;
            if let Some(attacker) = info.attacker {
                data.set("attacker", attacker)?;
            }
            if let Some(weapon) = info.weapon {
                data.set("weapon", weapon)?;
            }
            if let Some(projectile) = info.projectile {
                data.set("projectile", projectile)?;
            }
            data.set("damage", info.damage)?;
            data.set("bodyPart", info.body_part)?;
            data.set("critical", info.critical)?;
            data.set("sneak", info.sneak)?;
            K::Hit
        }
        E::Death(info) => {
            data.set("actor", info.actor)?;
            if let Some(killer) = info.killer {
                data.set("killer", killer)?;
            }
            K::Death
        }
        E::Activate(info) => {
            data.set("target", info.target)?;
            data.set("by", info.by)?;
            K::Activate
        }
        E::Combat((kind, actor, target)) => {
            data.set("actor", actor)?;
            data.set("target", target)?;
            kind
        }
        E::QuestStage((quest, stage)) => {
            data.set("quest", quest)?;
            data.set("stage", stage)?;
            K::QuestStage
        }
        E::Menu((kind, name)) => {
            data.set("name", name)?;
            kind
        }
        E::MessageBoxAnswer((id, answer)) => {
            data.set("id", id)?;
            data.set("answer", answer)?;
            K::MessageBoxAnswer
        }
        E::Tick(dt) => {
            data.set("dt", f64::from(dt))?;
            K::Tick
        }
    };
    Ok(vec![event_name(kind).into_js(ctx)?, data.into_value()])
}

pub fn hook<'js>(ctx: &Ctx<'js>, kind: Hook, bytes: &[u8]) -> Result<Vec<JsValue<'js>>> {
    let input = HookInput::decode(kind, bytes)
        .ok_or_else(|| Exception::throw_message(ctx, "invalid hook payload"))?;
    let data = Object::new(ctx.clone())?;
    match input {
        HookInput::Damage(input) => {
            data.set("base", input.base)?;
            data.set("target", input.target.raw())?;
            if let Some(attacker) = input.attacker {
                data.set("attacker", attacker.raw())?;
            }
            if let Some(weapon) = input.weapon {
                data.set("weapon", weapon.raw())?;
            }
        }
        HookInput::HitChance(input) => {
            data.set("base", input.base)?;
            data.set("target", input.target.raw())?;
            data.set("weapon", input.weapon.raw())?;
        }
        HookInput::BarterPrice(input) => {
            data.set("base", input.base)?;
            data.set("vendor", input.vendor.raw())?;
            data.set("item", input.item.raw())?;
            data.set("buying", input.buying)?;
        }
        HookInput::XpReward(input) => {
            data.set("base", input.base)?;
            data.set("source", input.source)?;
        }
        HookInput::LootRoll(input) => {
            data.set("base", input.base)?;
            data.set("holder", input.holder.raw())?;
            data.set("list", input.list.raw())?;
        }
        HookInput::FallDamage(input) => {
            data.set("base", input.base)?;
            data.set("actor", input.actor.raw())?;
        }
    }
    Ok(vec![hook_name(kind).into_js(ctx)?, data.into_value()])
}

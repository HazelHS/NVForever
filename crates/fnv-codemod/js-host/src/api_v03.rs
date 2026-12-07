// SPDX-License-Identifier: MIT OR Apache-2.0
//! JavaScript API 0.3 Pillar 1 modules (`nvforever.coopNet`, `nvforever.eventsV03`),
//! installed strictly when `codemod.api-version() == "0.3"`.

use crate::api::{error_code_str, throw_coded_error};
use nvforever_codemod::types::{Error as HostError, Vec3};
use nvforever_codemod::v02::Quat;
use nvforever_codemod::v03::{
    coop_net, events_v03, EventKindV03, EventV03, LobbyStatus, ModSyncEntry, NetOwnedHandle,
    PeerInfo, ReplicatedEntityKind, ReplicatedEntitySpec, ReplicatedEntityState,
};
use rquickjs::{
    class::Trace, function::Opt, Array, Class, Ctx, Exception, Function, JsLifetime, Object,
    Result, TypedArray, Value,
};

#[derive(Clone, Copy, Trace, JsLifetime)]
#[rquickjs::class(rename = "NetOwnedHandle")]
pub struct JsNetOwnedHandle {
    #[qjs(skip_trace)]
    inner: NetOwnedHandle,
}

fn host_err(ctx: &Ctx<'_>, e: HostError) -> rquickjs::Error {
    throw_coded_error(ctx, error_code_str(e.code), &e.message)
}

fn extract_handle(ctx: &Ctx<'_>, value: Value<'_>) -> Result<NetOwnedHandle> {
    let cls = Class::<JsNetOwnedHandle>::from_value(&value)
        .map_err(|_| Exception::throw_type(ctx, "expected a coopNet replicated-entity handle"))?;
    let inner = cls.borrow().inner;
    Ok(inner)
}

fn wrap_handle<'js>(
    ctx: Ctx<'js>,
    inner: NetOwnedHandle,
) -> Result<Class<'js, JsNetOwnedHandle>> {
    Class::instance(ctx, JsNetOwnedHandle { inner })
}

fn checked_u32(ctx: &Ctx<'_>, v: &Value<'_>, field: &str) -> Result<u32> {
    let Some(n) = v.as_number() else {
        return Err(Exception::throw_type(
            ctx,
            &format!("expected integer for {field}"),
        ));
    };
    if !n.is_finite() || n.fract() != 0.0 || n < 0.0 || n > f64::from(u32::MAX) {
        return Err(Exception::throw_range(
            ctx,
            &format!("{field} must be a non-negative u32 integer"),
        ));
    }
    Ok(n as u32)
}

fn checked_f32(ctx: &Ctx<'_>, v: &Value<'_>, field: &str) -> Result<f32> {
    let Some(n) = v.as_number() else {
        return Err(Exception::throw_type(
            ctx,
            &format!("expected number for {field}"),
        ));
    };
    if !n.is_finite() || n < f64::from(f32::MIN) || n > f64::from(f32::MAX) {
        return Err(Exception::throw_range(
            ctx,
            &format!("{field} must be a finite f32"),
        ));
    }
    Ok(n as f32)
}

fn parse_bytes(ctx: &Ctx<'_>, v: &Value<'_>, field: &str) -> Result<Vec<u8>> {
    if let Some(s) = v.as_string() {
        return Ok(s.to_string()?.into_bytes());
    }
    if let Ok(ta) = TypedArray::<u8>::from_value(v.clone()) {
        // SAFETY: QuickJS runs single-threaded on Wasm; slice is copied immediately.
        if let Some(slice) = unsafe { ta.as_bytes() } {
            return Ok(slice.to_vec());
        }
    }
    if let Some(arr) = v.as_array() {
        let mut out = Vec::with_capacity(arr.len());
        for i in 0..arr.len() {
            let elem: Value<'_> = arr.get(i)?;
            let n = checked_u32(ctx, &elem, field)?;
            let byte = u8::try_from(n).map_err(|_| {
                Exception::throw_range(ctx, &format!("{field} byte out of 0..=255 range"))
            })?;
            out.push(byte);
        }
        return Ok(out);
    }
    Err(Exception::throw_type(
        ctx,
        &format!("expected Uint8Array, byte array, or string for {field}"),
    ))
}

fn bytes_to_js<'js>(ctx: &Ctx<'js>, bytes: &[u8]) -> Result<Value<'js>> {
    let ta = TypedArray::<u8>::new(ctx.clone(), bytes)?;
    Ok(ta.into_value())
}

fn parse_vec3(ctx: &Ctx<'_>, v: &Value<'_>, field: &str) -> Result<Vec3> {
    let obj = v
        .as_object()
        .ok_or_else(|| Exception::throw_type(ctx, &format!("expected vec3 object for {field}")))?;
    let x = checked_f32(ctx, &obj.get::<_, Value<'_>>("x")?, "x")?;
    let y = checked_f32(ctx, &obj.get::<_, Value<'_>>("y")?, "y")?;
    let z = checked_f32(ctx, &obj.get::<_, Value<'_>>("z")?, "z")?;
    Ok(Vec3 { x, y, z })
}

fn parse_quat(ctx: &Ctx<'_>, v: &Value<'_>, field: &str) -> Result<Quat> {
    let obj = v
        .as_object()
        .ok_or_else(|| Exception::throw_type(ctx, &format!("expected quat object for {field}")))?;
    let x = checked_f32(ctx, &obj.get::<_, Value<'_>>("x")?, "x")?;
    let y = checked_f32(ctx, &obj.get::<_, Value<'_>>("y")?, "y")?;
    let z = checked_f32(ctx, &obj.get::<_, Value<'_>>("z")?, "z")?;
    let w = checked_f32(ctx, &obj.get::<_, Value<'_>>("w")?, "w")?;
    Ok(Quat { x, y, z, w })
}

fn vec3_obj<'js>(ctx: &Ctx<'js>, v: Vec3) -> Result<Object<'js>> {
    let o = Object::new(ctx.clone())?;
    o.set("x", f64::from(v.x))?;
    o.set("y", f64::from(v.y))?;
    o.set("z", f64::from(v.z))?;
    Ok(o)
}

fn quat_obj<'js>(ctx: &Ctx<'js>, q: Quat) -> Result<Object<'js>> {
    let o = Object::new(ctx.clone())?;
    o.set("x", f64::from(q.x))?;
    o.set("y", f64::from(q.y))?;
    o.set("z", f64::from(q.z))?;
    o.set("w", f64::from(q.w))?;
    Ok(o)
}

fn peer_obj<'js>(ctx: &Ctx<'js>, p: &PeerInfo) -> Result<Object<'js>> {
    let o = Object::new(ctx.clone())?;
    o.set("peerId", f64::from(p.peer_id))?;
    o.set("name", p.name.as_str())?;
    o.set("isHost", p.is_host)?;
    o.set("pingMs", f64::from(p.ping_ms))?;
    Ok(o)
}

fn mod_sync_obj<'js>(ctx: &Ctx<'js>, e: &ModSyncEntry) -> Result<Object<'js>> {
    let o = Object::new(ctx.clone())?;
    o.set("peerId", f64::from(e.peer_id))?;
    o.set("modId", e.mod_id.as_str())?;
    o.set("version", e.version.as_str())?;
    o.set("sha256", e.sha256.as_str())?;
    o.set("status", e.status.name())?;
    Ok(o)
}

fn lobby_status_obj<'js>(ctx: &Ctx<'js>, s: &LobbyStatus) -> Result<Object<'js>> {
    let o = Object::new(ctx.clone())?;
    o.set("connected", s.connected)?;
    o.set("isHost", s.is_host)?;
    o.set("localPeerId", f64::from(s.local_peer_id))?;
    let peers = Array::new(ctx.clone())?;
    for (i, p) in s.peers.iter().enumerate() {
        peers.set(i, peer_obj(ctx, p)?)?;
    }
    o.set("peers", peers)?;
    let sync = Array::new(ctx.clone())?;
    for (i, e) in s.mod_sync.iter().enumerate() {
        sync.set(i, mod_sync_obj(ctx, e)?)?;
    }
    o.set("modSync", sync)?;
    Ok(o)
}

fn entity_state_obj<'js>(ctx: &Ctx<'js>, s: &ReplicatedEntityState) -> Result<Object<'js>> {
    let o = Object::new(ctx.clone())?;
    o.set("entityKey", s.entity_key.as_str())?;
    o.set("ownerMod", s.owner_mod.as_str())?;
    o.set("kind", s.kind.name())?;
    o.set("pos", vec3_obj(ctx, s.pos)?)?;
    o.set("rot", quat_obj(ctx, s.rot)?)?;
    o.set("vel", vec3_obj(ctx, s.vel)?)?;
    o.set("meta", bytes_to_js(ctx, &s.meta)?)?;
    o.set("seq", f64::from(s.seq))?;
    Ok(o)
}

fn parse_event_kind_v03(ctx: &Ctx<'_>, name: &str) -> Result<EventKindV03> {
    match name {
        "net-message" => Ok(EventKindV03::NetMessage),
        "replicated-state-changed" => Ok(EventKindV03::ReplicatedStateChanged),
        "replicated-entity-updated" => Ok(EventKindV03::ReplicatedEntityUpdated),
        "peer-joined" => Ok(EventKindV03::PeerJoined),
        "peer-left" => Ok(EventKindV03::PeerLeft),
        _ => Err(Exception::throw_range(
            ctx,
            &format!("unknown eventsV03 kind {name:?}"),
        )),
    }
}

pub fn event_v03_args<'js>(ctx: &Ctx<'js>, event: EventV03) -> Result<Vec<Value<'js>>> {
    let o = Object::new(ctx.clone())?;
    match event {
        EventV03::NetMessage(info) => {
            o.set("kind", "net-message")?;
            o.set("senderPeer", f64::from(info.sender_peer))?;
            o.set("channel", info.channel)?;
            o.set("payload", bytes_to_js(ctx, &info.payload)?)?;
            o.set("reliable", info.reliable)?;
        }
        EventV03::ReplicatedStateChanged(info) => {
            o.set("kind", "replicated-state-changed")?;
            o.set("tableKey", info.table_key)?;
            o.set("entryKey", info.entry_key)?;
            match info.value {
                Some(v) => o.set("value", bytes_to_js(ctx, &v)?)?,
                None => o.set("value", Value::new_null(ctx.clone()))?,
            }
        }
        EventV03::ReplicatedEntityUpdated(info) => {
            o.set("kind", "replicated-entity-updated")?;
            o.set("entityKey", info.entity_key)?;
            o.set("removed", info.removed)?;
            match info.state {
                Some(s) => o.set("state", entity_state_obj(ctx, &s)?)?,
                None => o.set("state", Value::new_null(ctx.clone()))?,
            }
        }
        EventV03::PeerJoined(info) => {
            o.set("kind", "peer-joined")?;
            o.set("peer", peer_obj(ctx, &info.peer)?)?;
        }
        EventV03::PeerLeft(info) => {
            o.set("kind", "peer-left")?;
            o.set("peerId", f64::from(info.peer_id))?;
        }
    }
    Ok(vec![o.into_value()])
}

pub fn install<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    let coop = Object::new(ctx.clone())?;

    coop.set(
        "getLobbyStatus",
        Function::new(ctx.clone(), |ctx: Ctx<'js>| {
            lobby_status_obj(&ctx, &coop_net::get_lobby_status())
        })?,
    )?;

    coop.set(
        "sendToPeer",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, peer_id: Value<'js>, channel: String, payload: Value<'js>, reliable: bool| {
                let peer_id = checked_u32(&ctx, &peer_id, "peerId")?;
                let bytes = parse_bytes(&ctx, &payload, "payload")?;
                coop_net::send_to_peer(peer_id, &channel, &bytes, reliable)
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    coop.set(
        "sendToHost",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, channel: String, payload: Value<'js>, reliable: bool| {
                let bytes = parse_bytes(&ctx, &payload, "payload")?;
                coop_net::send_to_host(&channel, &bytes, reliable).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    coop.set(
        "broadcast",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, channel: String, payload: Value<'js>, reliable: bool| {
                let bytes = parse_bytes(&ctx, &payload, "payload")?;
                coop_net::broadcast(&channel, &bytes, reliable).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    coop.set(
        "setReplicatedState",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, table_key: String, entry_key: String, value: Value<'js>| {
                let bytes = parse_bytes(&ctx, &value, "value")?;
                coop_net::set_replicated_state(&table_key, &entry_key, &bytes)
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    coop.set(
        "deleteReplicatedState",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, table_key: String, entry_key: String| {
            coop_net::delete_replicated_state(&table_key, &entry_key)
                .map_err(|e| host_err(&ctx, e))
        })?,
    )?;

    coop.set(
        "getReplicatedState",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, table_key: String, entry_key: String| {
            match coop_net::get_replicated_state(&table_key, &entry_key) {
                Some(bytes) => bytes_to_js(&ctx, &bytes),
                None => Ok(Value::new_null(ctx)),
            }
        })?,
    )?;

    coop.set(
        "listReplicatedKeys",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, table_key: String| -> Result<Array<'js>> {
            let arr = Array::new(ctx)?;
            for (i, k) in coop_net::list_replicated_keys(&table_key)
                .into_iter()
                .enumerate()
            {
                arr.set(i, k)?;
            }
            Ok(arr)
        })?,
    )?;

    coop.set(
        "registerReplicatedEntity",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, spec: Object<'js>| {
            let entity_key: String = spec.get("entityKey")?;
            let kind_str: String = spec.get("kind")?;
            let kind = ReplicatedEntityKind::from_name(&kind_str).ok_or_else(|| {
                Exception::throw_range(
                    &ctx,
                    &format!("unknown replicated entity kind {kind_str:?}"),
                )
            })?;
            let pos = parse_vec3(&ctx, &spec.get::<_, Value<'js>>("pos")?, "pos")?;
            let rot = parse_quat(&ctx, &spec.get::<_, Value<'js>>("rot")?, "rot")?;
            let vel_val: Value<'js> = spec.get("vel")?;
            let vel = if vel_val.is_undefined() || vel_val.is_null() {
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                }
            } else {
                parse_vec3(&ctx, &vel_val, "vel")?
            };
            let meta_val: Value<'js> = spec.get("meta")?;
            let meta = if meta_val.is_undefined() || meta_val.is_null() {
                Vec::new()
            } else {
                parse_bytes(&ctx, &meta_val, "meta")?
            };
            let h = coop_net::register_replicated_entity(&ReplicatedEntitySpec {
                entity_key,
                kind,
                pos,
                rot,
                vel,
                meta,
            })
            .map_err(|e| host_err(&ctx, e))?;
            wrap_handle(ctx, h)
        })?,
    )?;

    coop.set(
        "updateReplicatedEntity",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>,
             handle: Value<'js>,
             pos_v: Value<'js>,
             rot_v: Value<'js>,
             vel_v: Value<'js>,
             meta_v: Opt<Value<'js>>| {
                let h = extract_handle(&ctx, handle)?;
                let pos = parse_vec3(&ctx, &pos_v, "pos")?;
                let rot = parse_quat(&ctx, &rot_v, "rot")?;
                let vel = parse_vec3(&ctx, &vel_v, "vel")?;
                let meta = match meta_v.0 {
                    Some(v) if !v.is_undefined() && !v.is_null() => {
                        Some(parse_bytes(&ctx, &v, "meta")?)
                    }
                    _ => None,
                };
                coop_net::update_replicated_entity(h, pos, rot, vel, meta.as_deref())
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    coop.set(
        "removeReplicatedEntity",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, handle: Value<'js>| {
            let h = extract_handle(&ctx, handle)?;
            coop_net::remove_replicated_entity(h).map_err(|e| host_err(&ctx, e))
        })?,
    )?;

    coop.set(
        "getReplicatedEntity",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, entity_key: String| -> Result<Value<'js>> {
            match coop_net::get_replicated_entity(&entity_key) {
                Some(state) => Ok(entity_state_obj(&ctx, &state)?.into_value()),
                None => Ok(Value::new_null(ctx)),
            }
        })?,
    )?;

    coop.set(
        "listReplicatedEntities",
        Function::new(ctx.clone(), |ctx: Ctx<'js>| -> Result<Array<'js>> {
            let arr = Array::new(ctx.clone())?;
            for (i, state) in coop_net::list_replicated_entities().iter().enumerate() {
                arr.set(i, entity_state_obj(&ctx, state)?)?;
            }
            Ok(arr)
        })?,
    )?;

    let ev = Object::new(ctx.clone())?;
    ev.set(
        "subscribe",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, kind: String| {
            let k = parse_event_kind_v03(&ctx, &kind)?;
            events_v03::subscribe_v03(k);
            Ok::<(), rquickjs::Error>(())
        })?,
    )?;
    ev.set(
        "unsubscribe",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, kind: String| {
            let k = parse_event_kind_v03(&ctx, &kind)?;
            events_v03::unsubscribe_v03(k);
            Ok::<(), rquickjs::Error>(())
        })?,
    )?;

    nv.set("coopNet", coop)?;
    nv.set("eventsV03", ev)?;
    Ok(())
}

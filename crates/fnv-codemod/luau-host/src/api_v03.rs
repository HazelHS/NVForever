// SPDX-License-Identifier: MIT OR Apache-2.0
//! Luau API 0.3 Pillar 1 modules (`coop_net`, `events_v03`), installed strictly
//! when `codemod.api-version() == "0.3"`.
//!
//! Host errors return `nil, { code = "...", message = "..." }` with the WIT
//! error-code spelling. Wrong Luau argument types raise a Luau error.

use mlua::{AnyUserData, Error, Lua, LuaString, MultiValue, Result, Table, UserData, Value};
use nvforever_codemod::types::{Error as HostError, ErrorCode, Vec3};
use nvforever_codemod::v02::{Quat, Rgba};
use nvforever_codemod::v03::{
    coop_net, events_v03, world_builder, DoorPortalSpec, EventKindV03, EventV03, InteriorCellSpec,
    LobbyStatus, ModSyncEntry, NavmeshQuad, NavmeshRegionSpec, NetOwnedHandle, PeerInfo,
    ReplicatedEntityKind, ReplicatedEntitySpec, ReplicatedEntityState, SpawnPoint,
    TerrainBrushKind, TerrainSculptSpec, WorldOwnedHandle,
};

#[derive(Clone, Copy)]
struct NetHandle(NetOwnedHandle);

impl UserData for NetHandle {}

#[derive(Clone, Copy)]
struct WorldHandle(WorldOwnedHandle);

impl UserData for WorldHandle {}

fn code(code: ErrorCode) -> &'static str {
    match code {
        ErrorCode::NotFound => "not-found",
        ErrorCode::WrongType => "wrong-type",
        ErrorCode::NotLoaded => "not-loaded",
        ErrorCode::InvalidArg => "invalid-arg",
        ErrorCode::Denied => "denied",
        ErrorCode::WrongStage => "wrong-stage",
        ErrorCode::Failed => "failed",
    }
}

fn error_table(lua: &Lua, error: HostError) -> Result<Table> {
    let table = lua.create_table()?;
    table.set("code", code(error.code))?;
    table.set("message", error.message)?;
    Ok(table)
}

fn multi_err(lua: &Lua, error: HostError) -> Result<MultiValue> {
    Ok(MultiValue::from_iter([
        Value::Nil,
        Value::Table(error_table(lua, error)?),
    ]))
}

fn multi_ok_unit() -> Result<MultiValue> {
    Ok(MultiValue::from_iter([Value::Boolean(true)]))
}

fn wrap_handle(lua: &Lua, h: NetOwnedHandle) -> Result<MultiValue> {
    let ud: AnyUserData = lua.create_userdata(NetHandle(h))?;
    Ok(MultiValue::from_iter([Value::UserData(ud)]))
}

fn extract_handle(value: &Value) -> Result<NetOwnedHandle> {
    match value {
        Value::UserData(ud) => ud
            .borrow::<NetHandle>()
            .map(|h| h.0)
            .map_err(|_| Error::runtime("expected a coop_net replicated-entity handle")),
        _ => Err(Error::runtime("expected a coop_net replicated-entity handle")),
    }
}

fn checked_u32(v: &Value, field: &str) -> Result<u32> {
    match v {
        Value::Integer(n) => u32::try_from(*n)
            .map_err(|_| Error::runtime(format!("{field} must be a non-negative u32 integer"))),
        Value::Number(n) => {
            if !n.is_finite() || n.fract() != 0.0 || *n < 0.0 || *n > f64::from(u32::MAX) {
                return Err(Error::runtime(format!(
                    "{field} must be a non-negative u32 integer"
                )));
            }
            Ok(*n as u32)
        }
        _ => Err(Error::runtime(format!("expected integer for {field}"))),
    }
}

fn checked_f32(v: &Value, field: &str) -> Result<f32> {
    match v {
        Value::Number(n) => {
            if !n.is_finite() || *n < f64::from(f32::MIN) || *n > f64::from(f32::MAX) {
                return Err(Error::runtime(format!("{field} must be a finite f32")));
            }
            Ok(*n as f32)
        }
        Value::Integer(n) => Ok(*n as f32),
        _ => Err(Error::runtime(format!("expected number for {field}"))),
    }
}

fn parse_bytes(v: &Value, field: &str) -> Result<Vec<u8>> {
    match v {
        Value::String(s) => Ok(s.as_bytes().to_vec()),
        Value::Table(t) => {
            let mut out = Vec::new();
            for item in t.sequence_values::<Value>() {
                let b = checked_u32(&item?, field)?;
                let byte = u8::try_from(b)
                    .map_err(|_| Error::runtime(format!("{field} byte out of 0..=255 range")))?;
                out.push(byte);
            }
            Ok(out)
        }
        _ => Err(Error::runtime(format!(
            "expected string or byte array for {field}"
        ))),
    }
}

fn parse_vec3(v: &Value, field: &str) -> Result<Vec3> {
    let Value::Table(t) = v else {
        return Err(Error::runtime(format!("expected vec3 table for {field}")));
    };
    let x = checked_f32(&t.get::<Value>("x")?, "x")?;
    let y = checked_f32(&t.get::<Value>("y")?, "y")?;
    let z = checked_f32(&t.get::<Value>("z")?, "z")?;
    Ok(Vec3 { x, y, z })
}

fn parse_quat(v: &Value, field: &str) -> Result<Quat> {
    let Value::Table(t) = v else {
        return Err(Error::runtime(format!("expected quat table for {field}")));
    };
    let x = checked_f32(&t.get::<Value>("x")?, "x")?;
    let y = checked_f32(&t.get::<Value>("y")?, "y")?;
    let z = checked_f32(&t.get::<Value>("z")?, "z")?;
    let w = checked_f32(&t.get::<Value>("w")?, "w")?;
    Ok(Quat { x, y, z, w })
}

fn vec3_table(lua: &Lua, v: Vec3) -> Result<Table> {
    let t = lua.create_table()?;
    t.set("x", f64::from(v.x))?;
    t.set("y", f64::from(v.y))?;
    t.set("z", f64::from(v.z))?;
    Ok(t)
}

fn quat_table(lua: &Lua, q: Quat) -> Result<Table> {
    let t = lua.create_table()?;
    t.set("x", f64::from(q.x))?;
    t.set("y", f64::from(q.y))?;
    t.set("z", f64::from(q.z))?;
    t.set("w", f64::from(q.w))?;
    Ok(t)
}

fn peer_table(lua: &Lua, p: &PeerInfo) -> Result<Table> {
    let t = lua.create_table()?;
    t.set("peer_id", p.peer_id)?;
    t.set("name", p.name.as_str())?;
    t.set("is_host", p.is_host)?;
    t.set("ping_ms", p.ping_ms)?;
    Ok(t)
}

fn mod_sync_table(lua: &Lua, e: &ModSyncEntry) -> Result<Table> {
    let t = lua.create_table()?;
    t.set("peer_id", e.peer_id)?;
    t.set("mod_id", e.mod_id.as_str())?;
    t.set("version", e.version.as_str())?;
    t.set("sha256", e.sha256.as_str())?;
    t.set("status", e.status.name())?;
    Ok(t)
}

fn lobby_status_table(lua: &Lua, s: &LobbyStatus) -> Result<Table> {
    let t = lua.create_table()?;
    t.set("connected", s.connected)?;
    t.set("is_host", s.is_host)?;
    t.set("local_peer_id", s.local_peer_id)?;
    let peers = lua.create_table()?;
    for (i, p) in s.peers.iter().enumerate() {
        peers.set(i + 1, peer_table(lua, p)?)?;
    }
    t.set("peers", peers)?;
    let sync = lua.create_table()?;
    for (i, e) in s.mod_sync.iter().enumerate() {
        sync.set(i + 1, mod_sync_table(lua, e)?)?;
    }
    t.set("mod_sync", sync)?;
    Ok(t)
}

fn entity_state_table(lua: &Lua, s: &ReplicatedEntityState) -> Result<Table> {
    let t = lua.create_table()?;
    t.set("entity_key", s.entity_key.as_str())?;
    t.set("owner_mod", s.owner_mod.as_str())?;
    t.set("kind", s.kind.name())?;
    t.set("pos", vec3_table(lua, s.pos)?)?;
    t.set("rot", quat_table(lua, s.rot)?)?;
    t.set("vel", vec3_table(lua, s.vel)?)?;
    t.set("meta", lua.create_string(&s.meta)?)?;
    t.set("seq", s.seq)?;
    Ok(t)
}

fn wrap_world_handle(lua: &Lua, h: WorldOwnedHandle) -> Result<MultiValue> {
    let ud: AnyUserData = lua.create_userdata(WorldHandle(h))?;
    Ok(MultiValue::from_iter([Value::UserData(ud)]))
}

fn extract_world_handle(value: &Value) -> Result<WorldOwnedHandle> {
    match value {
        Value::UserData(ud) => ud
            .borrow::<WorldHandle>()
            .map(|h| h.0)
            .map_err(|_| Error::runtime("expected a world_builder handle")),
        _ => Err(Error::runtime("expected a world_builder handle")),
    }
}

fn parse_rgba(v: &Value, field: &str) -> Result<Rgba> {
    let Value::Table(t) = v else {
        return Err(Error::runtime(format!("expected rgba table for {field}")));
    };
    let r = checked_f32(&t.get::<Value>("r")?, "r")?;
    let g = checked_f32(&t.get::<Value>("g")?, "g")?;
    let b = checked_f32(&t.get::<Value>("b")?, "b")?;
    let a = match t.get::<Value>("a")? {
        Value::Nil => 1.0,
        av => checked_f32(&av, "a")?,
    };
    Ok(Rgba { r, g, b, a })
}

fn opt_string(t: &Table, key: &str) -> Result<Option<String>> {
    match t.get::<Value>(key)? {
        Value::Nil => Ok(None),
        Value::String(s) => Ok(Some(s.to_str()?.to_owned())),
        _ => Err(Error::runtime(format!("expected string or nil for {key}"))),
    }
}

fn parse_event_kind_v03(name: &str) -> Result<EventKindV03> {
    match name {
        "net-message" => Ok(EventKindV03::NetMessage),
        "replicated-state-changed" => Ok(EventKindV03::ReplicatedStateChanged),
        "replicated-entity-updated" => Ok(EventKindV03::ReplicatedEntityUpdated),
        "peer-joined" => Ok(EventKindV03::PeerJoined),
        "peer-left" => Ok(EventKindV03::PeerLeft),
        "portal-traversed" => Ok(EventKindV03::PortalTraversed),
        _ => Err(Error::runtime(format!("unknown events_v03 kind {name:?}"))),
    }
}

pub fn event_v03_args(lua: &Lua, event: EventV03) -> Result<MultiValue> {
    let t = lua.create_table()?;
    match event {
        EventV03::NetMessage(info) => {
            t.set("kind", "net-message")?;
            t.set("sender_peer", info.sender_peer)?;
            t.set("channel", info.channel)?;
            t.set("payload", lua.create_string(&info.payload)?)?;
            t.set("reliable", info.reliable)?;
        }
        EventV03::ReplicatedStateChanged(info) => {
            t.set("kind", "replicated-state-changed")?;
            t.set("table_key", info.table_key)?;
            t.set("entry_key", info.entry_key)?;
            match info.value {
                Some(v) => t.set("value", lua.create_string(&v)?)?,
                None => t.set("value", Value::Nil)?,
            }
        }
        EventV03::ReplicatedEntityUpdated(info) => {
            t.set("kind", "replicated-entity-updated")?;
            t.set("entity_key", info.entity_key)?;
            t.set("removed", info.removed)?;
            match info.state {
                Some(s) => t.set("state", entity_state_table(lua, &s)?)?,
                None => t.set("state", Value::Nil)?,
            }
        }
        EventV03::PeerJoined(info) => {
            t.set("kind", "peer-joined")?;
            t.set("peer", peer_table(lua, &info.peer)?)?;
        }
        EventV03::PeerLeft(info) => {
            t.set("kind", "peer-left")?;
            t.set("peer_id", info.peer_id)?;
        }
        EventV03::PortalTraversed(info) => {
            t.set("kind", "portal-traversed")?;
            t.set("portal_handle", info.portal_handle)?;
            t.set("actor", info.actor)?;
            match info.dst_cell {
                Some(c) => t.set("dst_cell", c)?,
                None => t.set("dst_cell", Value::Nil)?,
            }
        }
    }
    Ok(MultiValue::from_iter([Value::Table(t)]))
}

pub fn install(lua: &Lua) -> Result<()> {
    let coop = lua.create_table()?;

    coop.set(
        "get_lobby_status",
        lua.create_function(|lua, ()| lobby_status_table(lua, &coop_net::get_lobby_status()))?,
    )?;

    coop.set(
        "send_to_peer",
        lua.create_function(
            |lua, (peer_id, channel, payload, reliable): (Value, LuaString, Value, bool)| {
                let peer_id = checked_u32(&peer_id, "peer_id")?;
                let channel = channel.to_str()?.to_owned();
                let payload = parse_bytes(&payload, "payload")?;
                match coop_net::send_to_peer(peer_id, &channel, &payload, reliable) {
                    Ok(()) => multi_ok_unit(),
                    Err(e) => multi_err(lua, e),
                }
            },
        )?,
    )?;

    coop.set(
        "send_to_host",
        lua.create_function(|lua, (channel, payload, reliable): (LuaString, Value, bool)| {
            let channel = channel.to_str()?.to_owned();
            let payload = parse_bytes(&payload, "payload")?;
            match coop_net::send_to_host(&channel, &payload, reliable) {
                Ok(()) => multi_ok_unit(),
                Err(e) => multi_err(lua, e),
            }
        })?,
    )?;

    coop.set(
        "broadcast",
        lua.create_function(|lua, (channel, payload, reliable): (LuaString, Value, bool)| {
            let channel = channel.to_str()?.to_owned();
            let payload = parse_bytes(&payload, "payload")?;
            match coop_net::broadcast(&channel, &payload, reliable) {
                Ok(()) => multi_ok_unit(),
                Err(e) => multi_err(lua, e),
            }
        })?,
    )?;

    coop.set(
        "set_replicated_state",
        lua.create_function(|lua, (table_key, entry_key, value): (LuaString, LuaString, Value)| {
            let table_key = table_key.to_str()?.to_owned();
            let entry_key = entry_key.to_str()?.to_owned();
            let value = parse_bytes(&value, "value")?;
            match coop_net::set_replicated_state(&table_key, &entry_key, &value) {
                Ok(()) => multi_ok_unit(),
                Err(e) => multi_err(lua, e),
            }
        })?,
    )?;

    coop.set(
        "delete_replicated_state",
        lua.create_function(|lua, (table_key, entry_key): (LuaString, LuaString)| {
            let table_key = table_key.to_str()?.to_owned();
            let entry_key = entry_key.to_str()?.to_owned();
            match coop_net::delete_replicated_state(&table_key, &entry_key) {
                Ok(()) => multi_ok_unit(),
                Err(e) => multi_err(lua, e),
            }
        })?,
    )?;

    coop.set(
        "get_replicated_state",
        lua.create_function(|lua, (table_key, entry_key): (LuaString, LuaString)| {
            let table_key = table_key.to_str()?.to_owned();
            let entry_key = entry_key.to_str()?.to_owned();
            match coop_net::get_replicated_state(&table_key, &entry_key) {
                Some(bytes) => Ok(Value::String(lua.create_string(&bytes)?)),
                None => Ok(Value::Nil),
            }
        })?,
    )?;

    coop.set(
        "list_replicated_keys",
        lua.create_function(|lua, table_key: LuaString| {
            let keys = coop_net::list_replicated_keys(&table_key.to_str()?);
            let out = lua.create_table()?;
            for (i, k) in keys.into_iter().enumerate() {
                out.set(i + 1, k)?;
            }
            Ok(out)
        })?,
    )?;

    coop.set(
        "register_replicated_entity",
        lua.create_function(|lua, spec: Table| {
            let entity_key: String = spec.get("entity_key")?;
            let kind_str: String = spec.get("kind")?;
            let kind = ReplicatedEntityKind::from_name(&kind_str).ok_or_else(|| {
                Error::runtime(format!("unknown replicated entity kind {kind_str:?}"))
            })?;
            let pos = parse_vec3(&spec.get::<Value>("pos")?, "pos")?;
            let rot = parse_quat(&spec.get::<Value>("rot")?, "rot")?;
            let vel = match spec.get::<Value>("vel")? {
                Value::Nil => Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                },
                v => parse_vec3(&v, "vel")?,
            };
            let meta = match spec.get::<Value>("meta")? {
                Value::Nil => Vec::new(),
                v => parse_bytes(&v, "meta")?,
            };
            match coop_net::register_replicated_entity(&ReplicatedEntitySpec {
                entity_key,
                kind,
                pos,
                rot,
                vel,
                meta,
            }) {
                Ok(h) => wrap_handle(lua, h),
                Err(e) => multi_err(lua, e),
            }
        })?,
    )?;

    coop.set(
        "update_replicated_entity",
        lua.create_function(
            |lua, (handle_val, pos_v, rot_v, vel_v, meta_v): (Value, Value, Value, Value, Value)| {
                let h = extract_handle(&handle_val)?;
                let pos = parse_vec3(&pos_v, "pos")?;
                let rot = parse_quat(&rot_v, "rot")?;
                let vel = parse_vec3(&vel_v, "vel")?;
                let meta = match meta_v {
                    Value::Nil => None,
                    v => Some(parse_bytes(&v, "meta")?),
                };
                match coop_net::update_replicated_entity(h, pos, rot, vel, meta.as_deref()) {
                    Ok(()) => multi_ok_unit(),
                    Err(e) => multi_err(lua, e),
                }
            },
        )?,
    )?;

    coop.set(
        "remove_replicated_entity",
        lua.create_function(|lua, handle_val: Value| {
            let h = extract_handle(&handle_val)?;
            match coop_net::remove_replicated_entity(h) {
                Ok(()) => multi_ok_unit(),
                Err(e) => multi_err(lua, e),
            }
        })?,
    )?;

    coop.set(
        "get_replicated_entity",
        lua.create_function(|lua, entity_key: LuaString| {
            match coop_net::get_replicated_entity(&entity_key.to_str()?) {
                Some(state) => Ok(Value::Table(entity_state_table(lua, &state)?)),
                None => Ok(Value::Nil),
            }
        })?,
    )?;

    coop.set(
        "list_replicated_entities",
        lua.create_function(|lua, ()| {
            let out = lua.create_table()?;
            for (i, state) in coop_net::list_replicated_entities().iter().enumerate() {
                out.set(i + 1, entity_state_table(lua, state)?)?;
            }
            Ok(out)
        })?,
    )?;

    let ev = lua.create_table()?;
    ev.set(
        "subscribe",
        lua.create_function(|_, kind: LuaString| {
            let k = parse_event_kind_v03(&kind.to_str()?)?;
            events_v03::subscribe_v03(k);
            Ok(())
        })?,
    )?;
    ev.set(
        "unsubscribe",
        lua.create_function(|_, kind: LuaString| {
            let k = parse_event_kind_v03(&kind.to_str()?)?;
            events_v03::unsubscribe_v03(k);
            Ok(())
        })?,
    )?;

    let wb = lua.create_table()?;

    wb.set(
        "define_interior_cell",
        lua.create_function(|lua, spec: Table| {
            let cell_key: String = spec.get("cell_key")?;
            let name: String = spec.get("name")?;
            let bounds_min = parse_vec3(&spec.get::<Value>("bounds_min")?, "bounds_min")?;
            let bounds_max = parse_vec3(&spec.get::<Value>("bounds_max")?, "bounds_max")?;
            let ambient_color = parse_rgba(&spec.get::<Value>("ambient_color")?, "ambient_color")?;
            let ambient_intensity =
                checked_f32(&spec.get::<Value>("ambient_intensity")?, "ambient_intensity")?;
            let fog_color = parse_rgba(&spec.get::<Value>("fog_color")?, "fog_color")?;
            let fog_near = checked_f32(&spec.get::<Value>("fog_near")?, "fog_near")?;
            let fog_far = checked_f32(&spec.get::<Value>("fog_far")?, "fog_far")?;
            let ambient_audio = opt_string(&spec, "ambient_audio")?;
            let spawn_tbl: Table = spec.get("default_spawn")?;
            let default_spawn = SpawnPoint {
                pos: parse_vec3(&spawn_tbl.get::<Value>("pos")?, "default_spawn.pos")?,
                yaw: checked_f32(&spawn_tbl.get::<Value>("yaw")?, "default_spawn.yaw")?,
            };
            let shell_asset = opt_string(&spec, "shell_asset")?;
            let allow_fast_travel = match spec.get::<Value>("allow_fast_travel")? {
                Value::Nil => false,
                Value::Boolean(b) => b,
                _ => return Err(Error::runtime("expected boolean for allow_fast_travel")),
            };
            match world_builder::define_interior_cell(&InteriorCellSpec {
                cell_key,
                name,
                bounds_min,
                bounds_max,
                ambient_color,
                ambient_intensity,
                fog_color,
                fog_near,
                fog_far,
                ambient_audio,
                default_spawn,
                shell_asset,
                allow_fast_travel,
            }) {
                Ok(h) => wrap_world_handle(lua, h),
                Err(e) => multi_err(lua, e),
            }
        })?,
    )?;

    wb.set(
        "register_door_portal",
        lua.create_function(|lua, spec: Table| {
            let portal_key: String = spec.get("portal_key")?;
            let src_cell = opt_string(&spec, "src_cell")?;
            let src_pos = parse_vec3(&spec.get::<Value>("src_pos")?, "src_pos")?;
            let src_radius = checked_f32(&spec.get::<Value>("src_radius")?, "src_radius")?;
            let src_ref = match spec.get::<Value>("src_ref")? {
                Value::Nil => None,
                v => Some(checked_u32(&v, "src_ref")?),
            };
            let dst_cell = opt_string(&spec, "dst_cell")?;
            let dst_pos = parse_vec3(&spec.get::<Value>("dst_pos")?, "dst_pos")?;
            let dst_yaw = checked_f32(&spec.get::<Value>("dst_yaw")?, "dst_yaw")?;
            let prompt_text: String = spec.get("prompt_text")?;
            let visual_asset = opt_string(&spec, "visual_asset")?;
            match world_builder::register_door_portal(&DoorPortalSpec {
                portal_key,
                src_cell,
                src_pos,
                src_radius,
                src_ref,
                dst_cell,
                dst_pos,
                dst_yaw,
                prompt_text,
                visual_asset,
            }) {
                Ok(h) => wrap_world_handle(lua, h),
                Err(e) => multi_err(lua, e),
            }
        })?,
    )?;

    wb.set(
        "teleport_to_interior",
        lua.create_function(
            |lua, (cell_key, pos_v, yaw_v): (LuaString, Value, Value)| {
                let pos = match pos_v {
                    Value::Nil => None,
                    v => Some(parse_vec3(&v, "pos")?),
                };
                let yaw = match yaw_v {
                    Value::Nil => None,
                    v => Some(checked_f32(&v, "yaw")?),
                };
                match world_builder::teleport_to_interior(&cell_key.to_str()?, pos, yaw) {
                    Ok(()) => multi_ok_unit(),
                    Err(e) => multi_err(lua, e),
                }
            },
        )?,
    )?;

    wb.set(
        "exit_interior",
        lua.create_function(|lua, ()| match world_builder::exit_interior() {
            Ok(()) => multi_ok_unit(),
            Err(e) => multi_err(lua, e),
        })?,
    )?;

    wb.set(
        "bake_navmesh_region",
        lua.create_function(|lua, spec: Table| {
            let region_key: String = spec.get("region_key")?;
            let cell = opt_string(&spec, "cell")?;
            let bounds_min = parse_vec3(&spec.get::<Value>("bounds_min")?, "bounds_min")?;
            let bounds_max = parse_vec3(&spec.get::<Value>("bounds_max")?, "bounds_max")?;
            let mut surfaces = Vec::new();
            if let Value::Table(list) = spec.get::<Value>("surfaces")? {
                for item in list.sequence_values::<Table>() {
                    let q = item?;
                    surfaces.push(NavmeshQuad {
                        p0: parse_vec3(&q.get::<Value>("p0")?, "p0")?,
                        p1: parse_vec3(&q.get::<Value>("p1")?, "p1")?,
                        p2: parse_vec3(&q.get::<Value>("p2")?, "p2")?,
                        p3: parse_vec3(&q.get::<Value>("p3")?, "p3")?,
                    });
                }
            }
            match world_builder::bake_navmesh_region(&NavmeshRegionSpec {
                region_key,
                cell,
                bounds_min,
                bounds_max,
                surfaces,
            }) {
                Ok(h) => wrap_world_handle(lua, h),
                Err(e) => multi_err(lua, e),
            }
        })?,
    )?;

    wb.set(
        "clear_navmesh_region",
        lua.create_function(|lua, handle_val: Value| {
            let h = extract_world_handle(&handle_val)?;
            match world_builder::clear_navmesh_region(h) {
                Ok(()) => multi_ok_unit(),
                Err(e) => multi_err(lua, e),
            }
        })?,
    )?;

    wb.set(
        "set_terrain_sculpt_layer",
        lua.create_function(|lua, (layer, spec): (LuaString, Table)| {
            let brush_str: String = spec.get("brush")?;
            let brush = TerrainBrushKind::from_name(&brush_str)
                .ok_or_else(|| Error::runtime(format!("unknown terrain brush {brush_str:?}")))?;
            let center = parse_vec3(&spec.get::<Value>("center")?, "center")?;
            let radius = checked_f32(&spec.get::<Value>("radius")?, "radius")?;
            let delta_height = checked_f32(&spec.get::<Value>("delta_height")?, "delta_height")?;
            let falloff = checked_f32(&spec.get::<Value>("falloff")?, "falloff")?;
            let splat_color = match spec.get::<Value>("splat_color")? {
                Value::Nil => None,
                v => Some(parse_rgba(&v, "splat_color")?),
            };
            match world_builder::set_terrain_sculpt_layer(
                &layer.to_str()?,
                TerrainSculptSpec {
                    brush,
                    center,
                    radius,
                    delta_height,
                    falloff,
                    splat_color,
                },
            ) {
                Ok(()) => multi_ok_unit(),
                Err(e) => multi_err(lua, e),
            }
        })?,
    )?;

    wb.set(
        "clear_terrain_sculpt_layer",
        lua.create_function(|lua, layer: LuaString| {
            match world_builder::clear_terrain_sculpt_layer(&layer.to_str()?) {
                Ok(()) => multi_ok_unit(),
                Err(e) => multi_err(lua, e),
            }
        })?,
    )?;

    let globals = lua.globals();
    globals.set("coop_net", coop)?;
    globals.set("world_builder", wb)?;
    globals.set("events_v03", ev)?;
    Ok(())
}

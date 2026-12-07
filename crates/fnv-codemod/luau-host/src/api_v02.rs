// SPDX-License-Identifier: MIT OR Apache-2.0
//! Luau `mod_scope` module for API 0.2 (installed only when `codemod.api-version() == "0.2"`).
//!
//! Host errors return `nil, { code = "...", message = "..." }` with the WIT
//! error-code spelling. Wrong Luau argument types raise a Luau error.
use mlua::{AnyUserData, Error, Lua, LuaString, MultiValue, Result, Table, UserData, Value};
use nvforever_codemod::types::{Error as HostError, ErrorCode};
use nvforever_codemod::v02::{mod_scope, HandleKind, OwnedHandle};

/// Opaque handle userdata. Scripts can only pass it back to host APIs.
#[derive(Clone, Copy)]
struct Handle(OwnedHandle);

impl UserData for Handle {}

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

fn text(value: &LuaString) -> Result<String> {
    let bytes = value.as_bytes();
    let s = std::str::from_utf8(bytes.as_ref()).map_err(Error::external)?;
    Ok(s.to_owned())
}

fn handle(value: &Value) -> Result<OwnedHandle> {
    match value {
        Value::UserData(ud) => ud
            .borrow::<Handle>()
            .map(|h| h.0)
            .map_err(|_| Error::runtime("expected a mod_scope handle")),
        _ => Err(Error::runtime("expected a mod_scope handle")),
    }
}

fn multi_err(lua: &Lua, error: HostError) -> Result<MultiValue> {
    Ok(MultiValue::from_iter([
        Value::Nil,
        Value::Table(error_table(lua, error)?),
    ]))
}

pub fn install(lua: &Lua) -> Result<()> {
    let lib = lua.create_table()?;
    lib.set(
        "clear_layer",
        lua.create_function(|lua, name: LuaString| match mod_scope::clear_layer(&text(&name)?) {
            Ok(changed) => Ok(MultiValue::from_iter([Value::Boolean(changed)])),
            Err(error) => multi_err(lua, error),
        })?,
    )?;
    lib.set(
        "release_handle",
        lua.create_function(|lua, value: Value| match mod_scope::release_handle(handle(&value)?) {
            Ok(()) => Ok(MultiValue::from_iter([Value::Boolean(true)])),
            Err(error) => multi_err(lua, error),
        })?,
    )?;
    lib.set(
        "handle",
        lua.create_function(|lua, (token, kind): (f64, LuaString)| {
            if !token.is_finite()
                || token.fract() != 0.0
                || token < 1.0
                || token > 9_007_199_254_740_991.0
            {
                return Err(Error::runtime("handle tokens are positive integers"));
            }
            let token = token as u64;
            let kind = HandleKind::from_name(&text(&kind)?)
                .ok_or_else(|| Error::runtime("unknown handle kind"))?;
            let ud: AnyUserData = lua.create_userdata(Handle(OwnedHandle { token, kind }))?;
            Ok(ud)
        })?,
    )?;
    lib.set(
        "token",
        lua.create_function(|_, value: Value| {
            let token = handle(&value)?.token;
            if token > 9_007_199_254_740_991 {
                return Err(Error::runtime("handle token exceeds the Luau exact integer range"));
            }
            Ok(token as f64)
        })?,
    )?;
    lib.set(
        "kind",
        lua.create_function(|_, value: Value| Ok(handle(&value)?.kind.name()))?,
    )?;
    lua.globals().set("mod_scope", lib)?;
    Ok(())
}

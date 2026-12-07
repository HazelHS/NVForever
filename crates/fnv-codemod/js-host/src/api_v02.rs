// SPDX-License-Identifier: MIT OR Apache-2.0
//! JavaScript `nvforever.modScope` module for API 0.2 (installed only when
//! `codemod.api-version() == "0.2"`).
//!
//! Host errors throw an `Error` instance with `.code` set to the WIT kebab-case
//! error code (`"not-found"`, `"invalid-arg"`, `"wrong-stage"`, etc.) and
//! `.message` set to the host message. Invalid JS argument types throw `TypeError`.
use crate::api::{error_code_str, throw_coded_error};
use nvforever_codemod::v02::{mod_scope, HandleKind, OwnedHandle};
use rquickjs::{class::Trace, Class, Ctx, Exception, Function, JsLifetime, Object, Result, Value};

/// Opaque handle class wrapper. Plain JS objects are rejected by `releaseHandle`.
#[derive(Clone, Copy, Trace, JsLifetime)]
#[rquickjs::class(rename = "OwnedHandle")]
pub struct JsOwnedHandle {
    #[qjs(skip_trace)]
    inner: OwnedHandle,
}

fn extract_handle(ctx: &Ctx<'_>, value: Value<'_>) -> Result<OwnedHandle> {
    let cls = Class::<JsOwnedHandle>::from_value(&value)
        .map_err(|_| Exception::throw_type(ctx, "expected a modScope handle"))?;
    let inner = cls.borrow().inner;
    Ok(inner)
}

fn make_handle<'js>(
    ctx: Ctx<'js>,
    token: f64,
    kind: String,
) -> Result<Class<'js, JsOwnedHandle>> {
    if !token.is_finite()
        || token.fract() != 0.0
        || token < 1.0
        || token > 9_007_199_254_740_991.0
    {
        return Err(Exception::throw_range(
            &ctx,
            "handle tokens are positive safe integers",
        ));
    }
    let kind = HandleKind::from_name(&kind)
        .ok_or_else(|| Exception::throw_range(&ctx, "unknown handle kind"))?;
    Class::instance(
        ctx,
        JsOwnedHandle {
            inner: OwnedHandle {
                token: token as u64,
                kind,
            },
        },
    )
}

pub fn install<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    let lib = Object::new(ctx.clone())?;
    lib.set(
        "clearLayer",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, name: String| -> Result<bool> {
            mod_scope::clear_layer(&name)
                .map_err(|e| throw_coded_error(&ctx, error_code_str(e.code), &e.message))
        })?,
    )?;
    lib.set(
        "releaseHandle",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, value: Value<'_>| -> Result<()> {
            let handle = extract_handle(&ctx, value)?;
            mod_scope::release_handle(handle)
                .map_err(|e| throw_coded_error(&ctx, error_code_str(e.code), &e.message))
        })?,
    )?;
    lib.set("handle", Function::new(ctx.clone(), make_handle)?)?;
    lib.set(
        "token",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, value: Value<'_>| -> Result<f64> {
            let token = extract_handle(&ctx, value)?.token;
            if token > 9_007_199_254_740_991 {
                return Err(Exception::throw_range(
                    &ctx,
                    "handle token exceeds JS safe integer range",
                ));
            }
            Ok(token as f64)
        })?,
    )?;
    lib.set(
        "kind",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, value: Value<'_>| -> Result<&'static str> {
                Ok(extract_handle(&ctx, value)?.kind.name())
            },
        )?,
    )?;
    nv.set("modScope", lib)?;
    Ok(())
}

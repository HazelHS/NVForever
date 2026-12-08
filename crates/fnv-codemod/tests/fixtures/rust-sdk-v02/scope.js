// SPDX-License-Identifier: MIT OR Apache-2.0
// JavaScript twin of the rust-sdk-v02 fixture: same functions, same result text.
let clearId, releaseId, trapId;

function onInit() {
    clearId = nvforever.script.registerFunction(
        "Scope_Clear",
        [{ name: "name", kind: "text" }],
        "text",
    );
    releaseId = nvforever.script.registerFunction(
        "Scope_Release",
        [
            { name: "token", kind: "int" },
            { name: "kind", kind: "text" },
        ],
        "text",
    );
    trapId = nvforever.script.registerFunction("Scope_Trap", [], "int");
}

function onCall(id, args, _context) {
    if (id === clearId) {
        try {
            const changed = nvforever.modScope.clearLayer(args[0]);
            return "ok:" + String(changed);
        } catch (err) {
            return "err:" + err.code + ":" + err.message;
        }
    } else if (id === releaseId) {
        const handle = nvforever.modScope.handle(args[0], args[1]);
        if (
            nvforever.modScope.token(handle) !== args[0] ||
            nvforever.modScope.kind(handle) !== args[1]
        ) {
            throw new Error("handle round-trip mismatch");
        }
        try {
            nvforever.modScope.releaseHandle(handle);
            return "ok";
        } catch (err) {
            return "err:" + err.code + ":" + err.message;
        }
    } else if (id === trapId) {
        while (true) {}
    }
    throw new Error("unknown function ID");
}

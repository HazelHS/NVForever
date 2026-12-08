"""Unit tests for the zero-dependency NVForever Code Mods MCP server."""

from __future__ import annotations

import io
import json
import pathlib
import sys
import unittest

TOOLS_DIR = pathlib.Path(__file__).resolve().parents[1]
if str(TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(TOOLS_DIR))

import mcp_server  # noqa: E402


class McpServerTests(unittest.TestCase):
    def test_initialize_and_tools_list(self) -> None:
        init = mcp_server.handle_request({"jsonrpc": "2.0", "id": 1, "method": "initialize"})
        assert init is not None
        self.assertEqual(init["result"]["serverInfo"]["name"], "nvforever-codemods-mcp")
        self.assertEqual(
            mcp_server.handle_request({"jsonrpc": "2.0", "method": "notifications/initialized"}),
            None,
        )
        listed = mcp_server.handle_request({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})
        assert listed is not None
        names = {t["name"] for t in listed["result"]["tools"]}
        self.assertEqual(
            names,
            {
                "list_wit_interfaces",
                "read_codemod_doc",
                "validate_mod_manifest",
                "validate_post_wgsl",
                "scaffold_codemod",
            },
        )

    def test_list_wit_interfaces_parses_live_repo(self) -> None:
        res = mcp_server.tool_list_wit_interfaces({})
        versions = {entry["api_version"] for entry in res["wit_files"]}
        self.assertEqual(versions, {"0.1", "0.2", "0.3"})
        v03 = next(e for e in res["wit_files"] if e["api_version"] == "0.3")
        iface_names = {i["name"] for i in v03["interfaces"]}
        self.assertTrue(
            {
                "coop-net",
                "world-builder",
                "render-fx",
                "mod-interop",
                "anim-ik",
                "ui-menus",
                "world-sim",
                "events-v03",
            }.issubset(iface_names)
        )

    def test_read_codemod_doc_allowlist_and_path_traversal_guard(self) -> None:
        doc = mcp_server.tool_read_codemod_doc(
            {"path": "docs/codemods/api-0.3.md", "max_chars": 200}
        )
        self.assertIn("Code Mods API 0.3", doc["content"])
        self.assertTrue(doc["truncated"])

        for bad in (
            "../Cargo.toml",
            "docs/codemods/../../Cargo.toml",
            "/etc/passwd",
            "Cargo.toml",
            "docs/codemods/does-not-exist.md",
        ):
            with self.assertRaises((ValueError, FileNotFoundError)):
                mcp_server.tool_read_codemod_doc({"path": bad})

    def test_validate_mod_manifest_valid_invalid_and_forbidden_assets(self) -> None:
        valid_toml = (
            'id = "clean-hud"\n'
            'name = "Clean HUD"\n'
            'version = "0.1.0"\n'
            'api = "0.3"\n'
            'runtime = "luau"\n'
            'scripts = ["main.luau"]\n'
            'authors = ["Author"]\n'
            'license = "MIT OR Apache-2.0"\n'
            'description = "Example"\n'
            'function-prefix = "CleanHud_"\n'
            'permissions = ["events", "ui.menus", "render.shader"]\n'
        )
        ok = mcp_server.tool_validate_mod_manifest(
            {"manifest_toml": valid_toml, "files": ["codemod.toml", "main.luau", "assets/mesh.glb"]}
        )
        self.assertTrue(ok["valid"], ok)

        # Capability version mismatch (0.3 token in 0.1 mod) + forbidden game-data files.
        bad_toml = valid_toml.replace('api = "0.3"', 'api = "0.1"')
        bad = mcp_server.tool_validate_mod_manifest(
            {
                "manifest_toml": bad_toml,
                "files": ["data/sample.esm", "meshes/prop.nif", "textures/a.dds", "sfx/a.wav"],
            }
        )
        self.assertFalse(bad["valid"])
        joined = "\n".join(bad["errors"])
        self.assertIn("not available in api = '0.1'", joined)
        self.assertIn(".esm", joined)
        self.assertIn(".nif", joined)
        self.assertIn(".dds", joined)
        self.assertIn(".wav", joined)

    def test_validate_mod_manifest_id_length_and_function_prefix_parity(self) -> None:
        base_toml = (
            'id = "{mod_id}"\n'
            'name = "Clean HUD"\n'
            'version = "0.1.0"\n'
            'api = "0.3"\n'
            'runtime = "luau"\n'
            'scripts = ["main.luau"]\n'
            'authors = ["Author"]\n'
            'license = "MIT OR Apache-2.0"\n'
            'description = "Example"\n'
            '{prefix_line}'
            'permissions = ["events"]\n'
        )
        # 2-char ID fails (< 3).
        short_id = mcp_server.tool_validate_mod_manifest(
            {"manifest_toml": base_toml.format(mod_id="ab", prefix_line='function-prefix = "Ab"\n')}
        )
        self.assertFalse(short_id["valid"])
        self.assertIn("invalid id", "\n".join(short_id["errors"]))

        # 41-char ID fails (> 40).
        long_id = mcp_server.tool_validate_mod_manifest(
            {"manifest_toml": base_toml.format(mod_id="a" * 41, prefix_line='function-prefix = "LongId"\n')}
        )
        self.assertFalse(long_id["valid"])
        self.assertIn("invalid id", "\n".join(long_id["errors"]))

        # Missing function-prefix is a hard error (valid == False).
        missing_prefix = mcp_server.tool_validate_mod_manifest(
            {"manifest_toml": base_toml.format(mod_id="abc", prefix_line="")}
        )
        self.assertFalse(missing_prefix["valid"])
        self.assertIn("function-prefix", "\n".join(missing_prefix["errors"]))

        # Invalid function-prefix (starts with digit) is a hard error.
        bad_prefix = mcp_server.tool_validate_mod_manifest(
            {"manifest_toml": base_toml.format(mod_id="abc", prefix_line='function-prefix = "1Bad"\n')}
        )
        self.assertFalse(bad_prefix["valid"])
        self.assertIn("function-prefix", "\n".join(bad_prefix["errors"]))

        # Boundary valid IDs (3 chars and 40 chars) with valid ASCII script identifiers pass.
        for mod_id, prefix in (("abc", "_Mod"), ("a" * 40, "ValidPrefix1")):
            ok = mcp_server.tool_validate_mod_manifest(
                {
                    "manifest_toml": base_toml.format(
                        mod_id=mod_id, prefix_line=f'function-prefix = "{prefix}"\n'
                    )
                }
            )
            self.assertTrue(ok["valid"], f"expected valid for {mod_id!r}/{prefix!r}: {ok}")

    def test_validate_post_wgsl_valid_and_invalid(self) -> None:
        good = mcp_server.tool_validate_post_wgsl(
            {
                "wgsl_source": (
                    "fn mod_post(uv: vec2<f32>, scene: vec4<f32>, u: ModPostUniforms) -> vec4<f32> {\n"
                    "    let d = mod_depth(uv);\n"
                    "    let r = mod_view_ray(uv);\n"
                    "    return vec4<f32>(scene.rgb * d + r * 0.0, scene.a);\n"
                    "}\n"
                )
            }
        )
        self.assertTrue(good["valid"], good)
        self.assertTrue(good["uses_mod_depth"])
        self.assertTrue(good["uses_mod_view_ray"])

        bad = mcp_server.tool_validate_post_wgsl(
            {
                "wgsl_source": (
                    "@group(0) @binding(9) var<storage> buf: array<f32>;\n"
                    "override gain: f32 = 1.0;\n"
                    "@fragment fn fs() -> @location(0) vec4<f32> {\n"
                    "    loop { break; }\n"
                    "    discard;\n"
                    "}\n"
                )
            }
        )
        self.assertFalse(bad["valid"])
        joined = "\n".join(bad["errors"])
        self.assertIn("mod_post", joined)
        self.assertIn("@group", joined)
        self.assertIn("loops", joined)
        self.assertIn("discard", joined)
        self.assertIn("override", joined)

    def test_scaffold_codemod_all_languages_and_versions_validate(self) -> None:
        expected_rust_imports = {
            "0.1": "use nvforever_codemod::{events, export_codemod, log, CodeMod, Event};",
            "0.2": "use nvforever_codemod::{export_codemod_v02, v02::CodeModV02};",
            "0.3": "use nvforever_codemod::{export_codemod_v03, v03::CodeModV03};",
        }
        for api in ("0.1", "0.2", "0.3"):
            for lang in ("luau", "js", "rust"):
                res = mcp_server.tool_scaffold_codemod(
                    {"id": "starter-mod", "name": "Starter Mod", "api": api, "lang": lang}
                )
                self.assertIn("codemod.toml", res["files"])
                check = mcp_server.tool_validate_mod_manifest(
                    {"manifest_toml": res["files"]["codemod.toml"]}
                )
                self.assertTrue(check["valid"], f"failed for {api}/{lang}: {check}")
                if lang == "rust":
                    self.assertIn(expected_rust_imports[api], res["files"]["src/lib.rs"])

    def test_resources_list_and_read(self) -> None:
        listed = mcp_server.handle_request({"jsonrpc": "2.0", "id": 10, "method": "resources/list"})
        assert listed is not None
        uris = {r["uri"] for r in listed["result"]["resources"]}
        self.assertIn("nvf:///docs/codemods/llms.txt", uris)
        self.assertIn("nvf:///docs/codemods/api-0.3.md", uris)

        read = mcp_server.handle_request(
            {
                "jsonrpc": "2.0",
                "id": 11,
                "method": "resources/read",
                "params": {"uri": "nvf:///docs/codemods/llms.txt"},
            }
        )
        assert read is not None
        self.assertIn("NVForever Code Mods", read["result"]["contents"][0]["text"])

    def test_stdio_content_length_and_newline_framing(self) -> None:
        req1 = json.dumps({"jsonrpc": "2.0", "id": 1, "method": "ping"}).encode("utf-8")
        framed_in = io.BytesIO(f"Content-Length: {len(req1)}\r\n\r\n".encode("ascii") + req1)
        framed_out = io.BytesIO()
        mcp_server.serve_stdio(framed_in, framed_out)
        framed_out.seek(0)
        resp1, was_framed = mcp_server.read_framed_message(framed_out)
        self.assertTrue(was_framed)
        self.assertEqual(resp1, {"jsonrpc": "2.0", "id": 1, "result": {}})

        ndjson_in = io.BytesIO(req1 + b"\n")
        ndjson_out = io.BytesIO()
        mcp_server.serve_stdio(ndjson_in, ndjson_out)
        ndjson_out.seek(0)
        resp2, was_framed2 = mcp_server.read_framed_message(ndjson_out)
        self.assertFalse(was_framed2)
        self.assertEqual(resp2, {"jsonrpc": "2.0", "id": 1, "result": {}})


if __name__ == "__main__":
    unittest.main()

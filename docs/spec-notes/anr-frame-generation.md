# Apex Neural Rendering FG V.B20

## Sources and scope

- [documented: Apex Compute describes the addon as “for games that already use OptiScaler” and identifies the release's checksum list.](https://github.com/apex-compute/ANR/releases/tag/FG-V.B20)
- [documented: Apex Compute lists “Source code: coming soon” and describes the full package's OptiScaler source separately.](https://github.com/apex-compute/ANR/blob/FG-V.B20/README.md)
- [documented: Apex Compute says “Until then we do not allow any third party redistribution.”](https://github.com/apex-compute/ANR/issues/9#issuecomment-6857895225)
- [documented: Apex Compute's direct provider replay uses “Its own NGX D3D12 exports” with a host-side parameter map.](https://github.com/apex-compute/ANR/blob/FG-V.B20/record/replay/README.md)
- ANR release artifact verification found Vulkan NGX exports in the pinned DLL (`NVSDK_NGX_VULKAN_Init_Ext2`, `PopulateParameters_Impl`, `CreateFeature1`, `EvaluateFeature`, `ReleaseFeature`, `Shutdown1`). Their parameter ABI and Vulkan image layouts (`Backbuffer`: `SHADER_READ_ONLY_OPTIMAL`, `Depth`/`MVecs`: `TRANSFER_DST_OPTIMAL`, `OutputInterpolated`: `GENERAL`) match Apex Compute's public `record/capture/capture.cpp` and NVIDIA's `nvsdk_ngx_defs_dlssg.h` / `nvsdk_ngx_defs_vk.h` / `nvsdk_ngx_params.h`.

[design] Fork-only experimental runtime integration:
- Expose `ANR (Experimental)` (`anr`) on the `Frame generation` row under `Display › Frame Generation and Latency`, off by default so vanilla, FSR 3.1, and DLSS behavior remain unchanged.
- Provide opt-in download, verification, and removal in both `nvf-launcher` and in-game Settings (`Download Apex Neural Rendering…` and selecting `ANR (Experimental)` while files are missing). Require explicit affirmative consent naming `apex-compute/ANR`, `FG-V.B20`, absence of a standard open-source license, and experimental status; refuse network access when `--no-default-network` is active.
- Harden the Windows Vulkan loader (`anr_fg.rs`, `nvf_dlss_files::anr::Bundle`): lock the ancestor directory chain with `OBJ_DONT_REPARSE`, verify all 30 pinned files by size and SHA-256 (permitting only plain `nr_fg-*.log` runtime logs at the `anr` root across restarts), hold a read-only handle on `nvngx_dlssg.dll`, refuse `<exe>.local` DLL redirection before loading, verify the loaded module's `FileIdentity` and canonical path after `LoadLibraryExW`, refuse to collide if another `nvngx_dlssg.dll` (NVIDIA DLSS-G) is already loaded in-process, and fall back cleanly with a logged diagnostic on any failure.
- Present generated `Rgba16Float` (scRGB16) frames through NVForever's existing `fg_presenter` + `fg_ui_layer` pipeline without bundling any ANR binaries in git.

## Release pins

ANR release artifact verification via HTTPS matched the ZIP bytes to the publisher's
[SHA256SUMS.txt](https://github.com/apex-compute/ANR/releases/download/FG-V.B20/SHA256SUMS.txt).
The checksum file is 283 bytes with SHA-256
`b3b9c688ff9c5dddfc29797efcc770b86d256ebe21c186978596bc6f280608d4`.

- [anr-fg-V.B20-addon.zip](https://github.com/apex-compute/ANR/releases/download/FG-V.B20/anr-fg-V.B20-addon.zip)
  is 4,130,422 bytes with SHA-256
  `750885d982b0e58e815004da698999f3b85f20c84a28c33cc15ae54e555f70ae`.
- Its `nr_fg_package.json` publishes `provider_sha256`
  `138abe36a55003847dcf2b18c5e208138fb8e542b263cfeeb36613f362cee6f6`. The extracted
  `Apex Neural Rendering FG/dlssg/nvngx_dlssg.dll` matched that SHA-256 and is 3,684,136 bytes.
- The complete per-entry sizes and SHA-256 pins, derived from the ZIP after verifying its
  published digest, are recorded in
  [the built-in manifest](../../crates/nvf-dlss-files/src/download/anr/pins.rs).

[design] Fetch the whole limited-size archive through the shared native TLS client.
Allow one HTTPS redirect to a GitHub release asset host. Validate the archive pin before
parsing. Accept only the exact manifest paths, kinds and uncompressed sizes, and verify
each decompressed entry before writing anything. Install the 30 provider files under
`anr` with their provider-relative layout intact. Verify and discard the top-level
README, installers, uninstallers and package manifest. Ship none of the downloaded files.

## Publication

[design] Open and hold each ancestor from the Windows volume root using reparse
refusal. Stage on the same volume under a name derived from the process ID and a
counter, using one handle-relative `NtCreateFile(FILE_CREATE)` operation to create and
lock the new directory. Create provider directories and files relative to held
handles, record their file identities and verify against the pins before publication.
Publish with a handle rename that refuses to replace any existing name. An existing
tree must verify as-is, including refusal of hard-linked files. The installer never repairs it in place. Reopen and verify
names, file identities and pins after the rename.

[design] Roll back a failed post-publication check by renaming the installer-owned
directory by its handle to a fresh staging name. The Windows regression test
`anr_rollback_failure_preserves_replacement_and_retry_leaves_it_alone`
holds a replacement descendant open and observes NTFS refusing the rollback rename.
A refused rollback can leave the destination occupied. Cleanup
is best-effort and uses relative opens, recorded identities and delete-on-close for
this attempt's own entries. Directory deletion requires that it be empty. A process
terminated during staging can leave a uniquely named staging folder.

Windows validation covers insertion of a competing destination, failed publication
verification, blocked rollback with a replacement file, a junction in the ancestor
chain and a deliberate split-create/open mutation of the native staging call.

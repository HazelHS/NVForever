# Apex Neural Rendering FG V.B20

## Sources and scope

- [documented: Apex Compute describes the addon as “for games that already use OptiScaler” and identifies the release's checksum list.](https://github.com/apex-compute/ANR/releases/tag/FG-V.B20)
- [documented: Apex Compute lists “Source code: coming soon” and describes the full package's OptiScaler source separately.](https://github.com/apex-compute/ANR/blob/FG-V.B20/README.md)
- [documented: Apex Compute says “Until then we do not allow any third party redistribution.”](https://github.com/apex-compute/ANR/issues/9#issuecomment-6857895225)
- [documented: Apex Compute's direct provider replay uses “Its own NGX D3D12 exports” with a host-side parameter map.](https://github.com/apex-compute/ANR/blob/FG-V.B20/record/replay/README.md)
- ANR release artifact verification found Vulkan NGX exports in the pinned DLL. Export names alone do not specify the Vulkan parameter ABI, image layouts, device features, synchronization or presentation contract. The public D3D12 replay and the OptiScaler addon instructions cover different host paths.

[design] Provide a Windows download action on the existing Frame generation row, under
Display › Frame Generation and Latency. Require an affirmative answer to the owned
Windows prompt, with No selected by default. The prompt identifies the publisher,
beta release and absence of a published open-source license. The download action changes
neither the INI choice nor render configuration. When `--no-default-network` is present,
hide the action and refuse the request before opening the network. Start a background
worker after acknowledgment, suppress duplicate requests in the current session, and
allow retry after a failure. The existing Off, FSR 3.1 and DLSS modes retain their behavior.
This change does not execute the DLL. A native renderer integration needs a validated
Vulkan host contract and a hardened loader before exposing ANR as a selectable mode.

[design] A future Vulkan loader should pin read-only file handles, verify the identity
of the loaded module, and refuse an `<exe>.local` marker beside the executable.
Microsoft documents that DLL redirection can affect a load requested with a full path.
The marker check and library load are separate operations, so the proposed check
leaves a race in a writable executable directory.
[Microsoft DLL redirection documentation](https://learn.microsoft.com/en-us/windows/win32/dlls/dynamic-link-library-redirection)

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

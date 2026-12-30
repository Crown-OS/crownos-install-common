# CrownOS installation libraries

The desktop assistant and the live installer share this Cargo workspace. The
crates have no desktop dependency. Keep system calls that change partitions or
firmware in the host adapters.

| Crate | Responsibility |
| --- | --- |
| `install-platform` | Detect the host, native CPU, DMI product name or first device-tree identity. Refuse a translated process or a Mac on a PC installation path. |
| `install-catalog` | Verify the signed bytes, sequence, target, model, status, minimum assistant version and allowed staging paths. |
| `install-download` | Use HTTPS, resume bounded transfers, verify file hashes and recheck the private copy. |
| `install-preflight` | Check the live payload size, memory and CPU requirements. |
| `install-plan` | Check GPT boundaries and find aligned unallocated space. |
| `install-handoff` | Encode version 2 of `oobe.json`. Read legacy version 1 through a separate decoder. |
| `install-recovery` | Record the plan and each operation before it starts. Block a second attempt until the first record has been reconciled. |
| `install-ffi` | Expose stable catalog selection to the signed macOS apps through [the C header](crates/install-ffi/include/crownos_install.h). |

## Catalog contract

The public key is 32 Ed25519 bytes in hex. Verify the detached 64-byte
signature in hex against the original UTF-8 catalog bytes, including the last
newline. Do this before you decode the JSON. The publisher uses schema 1 and
a sequence that increases when the inventory changes. The caller must store
the newest accepted sequence and refuse older catalogs. The desktop assistant
does this on both sides of the authorization step. The Mac application stores
its sequence separately.

Use `Catalog::select` with a detected `Machine`. A host and a CPU identify a
generic x86 PC. Every other target also requires an exact hardware identity.
An ambiguous selection, a development entry, an unsigned download or a
preview without consent stops the installation. The C interface accepts
stable entries only. A return value of 0 means that the destination buffer
holds one NUL-terminated JSON entry. See the header for errors.

An authenticated release is only one condition for installation. The
assistant must still check storage, preserve the source OS and present the
plan for review. The live installer checks its own hardware and matches the
handoff to the disk again. Keep passwords, tokens and personal files out of
the handoff and the recovery record.

## Check the workspace

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo build --release --locked -p install-ffi
```

The last command writes `target/release/libinstall_ffi.a` on Unix. Build with
the native Rust target of each Mac package. From the parent CrownOS workspace,
`just distribution-check` tests the publisher and C interface together with a
temporary signing key and synthetic files.

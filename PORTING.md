# Overgrove on Linux

Written 1 January 2027. This branch makes Overgrove run natively on Linux: no Wine, no
virtual machine. It is a first stage, and this page says exactly what works, what does
not, and why.

## What is on Linux already

The **launching engine** (`core/`) builds and runs natively on Linux. That is everything
below the window: instances, versions and metadata, downloads with their checksums, Java
detection and Mojang's runtimes, accounts and sign-in, vanilla, Fabric, Quilt, Forge and
NeoForge, starting and watching the game, hosting servers for friends, server pings,
Realms, Modrinth packs, imports from other launchers, backups, skins and Discord presence.

`cargo test --manifest-path core/Cargo.toml` runs the engine's tests on Linux, and the
Linux workflow runs them on every push. `cargo build --release` makes an `overgrove`
binary; without the interface it starts and explains where things stand.

Half of the **interface** builds and is tested on Linux too now: everything that does not
touch a window. The world and its meshes, the scene and its camera, life and weather,
saves, schematics, textures, Modrinth and whole mod sets, trophies, the seasonal look,
reports, the pose math, and the small questions of memory and removal — all of it compiles
for both systems from the same files, and its tests run with the engine's in the Linux
workflow.

## What is Windows-only still

The other half of the **interface** (`src/`) is still Windows' own, drawn directly: the
window and its message loop (`main.rs`), the Direct3D 11 renderer with its eleven HLSL
shaders (`gfx.rs`), Direct2D text and shapes, the pages of the app (`app/`), UI Automation
for screen readers (`access.rs`), the installer and self-update. None of that exists on
Linux yet. The seams are cut, though: `mem.rs`, `trash.rs` and `pose.rs` carry the pieces
both halves need, and `net.rs` and `report.rs` split at the one place each wants a system
of its own. Bringing the rest over is a project of its own: a window and input layer
(winit), a renderer (wgpu would stand in for Direct3D 11, with the eleven HLSL shaders
translated), and text.

The **Horizon** loader downloads Horizon's own Windows builds; on Linux it stays
unavailable until Horizon ships a build of its own. **Bedrock** comes from Microsoft
Store and only exists on Windows; the engine answers accordingly.

## What the engine does differently on Linux

| Instead of | Linux uses |
|---|---|
| `%APPDATA%\Overgrove` | `$XDG_DATA_HOME/Overgrove`, usually `~/.local/share/Overgrove`. `OVERGROVE_HOME` wins over both. |
| DPAPI-encrypted sign-in tokens | The same file, readable only by its owner (mode 0600). No Linux service keeps secrets for programs like this one. |
| The recycle bin (`SHFileOperation`) | `gio trash` when the desktop has one; otherwise the folder is set aside whole under `trash/` in Overgrove's folder. Nothing is deleted for good. |
| DNS API for SRV records | A small DNS question of its own (UDP to the resolver in `/etc/resolv.conf`). |
| Job objects for the game and servers | A process group per program; a stuck server's whole group is ended, as the job did. |
| `CreateProcess` with no window | `process_group(0)`; Java prints to the pipes as it always did. |
| Window detection (`EnumWindows`) for the "Playing" phase | The game's own output decides the words on the bar; no window is asked. |
| `javaw.exe` | `bin/java`, found in `JAVA_HOME`, `PATH`, `/usr/lib/jvm`, `/usr/java`, `/opt`, `~/.jdks` and `~/.sdkman`. |
| Mojang's `windows-x64` runtimes | `linux-x64` (or `linux-arm64`, `linux-i386`). |
| Adoptium JDK as a zip | The same JDK as a tar archive, unpacked by Overgrove itself, permissions kept so `bin/java` still runs. |
| `;` in a classpath | `:`. |
| `win_args.txt` | `unix_args.txt`, which Forge and NeoForge write for Linux. |
| Named pipe to Discord | `discord-ipc-0..9` in `$XDG_RUNTIME_DIR`, the same protocol. |
| Registry scan for Microsoft Store's Bedrock | None; there is no store. |

Checksums never changed meaning: SHA-1 for Mojang's files, SHA-256 for Adoptium and
Horizon, SHA-512 for Modrinth packs — the same checks on both platforms.

## Building

```sh
cargo build --release          # the whole workspace; the interface waits on Linux
cargo test --manifest-path core/Cargo.toml
cargo build --release --target x86_64-pc-windows-msvc   # the Windows build, as ever
```

The `.cargo/config.toml` no longer pins a target: the workflows pass theirs, and a
player's machine builds for itself. libssl (OpenSSL) and pkg-config are wanted at build
time for the downloads, as on most Linux systems.

## The AppImage

`scripts/make-appimage.sh` packs a Linux build into one file with linuxdeploy. The Linux
workflow builds it on every run and publishes it to the release when a tag builds. Until
the interface arrives the file carries the engine: run from a terminal, it explains where
the port stands and points back here, and the window of the interface is the stage still
to come.

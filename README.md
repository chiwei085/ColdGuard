# ColdGuard

A fault-tolerant embedded system for the vaccine cold chain of a small clinic. Three ESP32 nodes (fridge, carrier box, inventory terminal) run FreeRTOS firmware, cooperate over MQTT, and operate inside a simulated physical environment.

- Report date: 2026-12-16
- Status: reported. The firmware loop and scenario replay run end to end, and `accept` is the source of truth for acceptance results.

<p align="center">
  <img src="docs/images/clinic.jpg" width="85%" alt="Clinic overview: fridge, carrier box and inventory terminal">
</p>

## Technology

| Item | Choice |
|---|---|
| Development and runtime | Linux x86_64: Ubuntu 22.04, 24.04, 26.04 and Debian 12, 13 (each verified in CI). On WSL2 the viewer runs as a Windows program and uses the GPU |
| Firmware | ESP-IDF, C, FreeRTOS |
| Target chip | ESP32-S3 |
| Chip emulation | [esp-emu](https://github.com/espressif/esp-emulator) 1.2.0 |
| Physics simulation and coordination | Rust |
| 3D rendering | Rust, Bevy |
| Message broker | Mosquitto |

## Environment

Requires [rustup](https://rustup.rs) and [uv](https://docs.astral.sh/uv/). Versions are pinned in `toolchain.toml` and `rust-toolchain.toml`. All other tools are installed under `.tools/`.

```sh
cargo run -- doctor                # check the environment and list apt commands for missing system packages
cargo run -- setup                 # install tools, build the smoke firmware, then run doctor
cargo run -- exec idf.py --version # run a command inside the project environment
```

To reproduce CI for one distribution in a clean container (installs apt packages, rustup and uv, then runs setup and tests. Acceptance is not part of CI):

```sh
git worktree add ../coldguard-ci   # the container writes .tools and target as root, so use a separate worktree
docker run --rm -v "$PWD/../coldguard-ci:/work" -w /work debian:12 scripts/ci
```

Supported distributions are listed under `host.os` in `toolchain.toml`, and CI builds its matrix from that list. WSL2 has no usable Linux GPU driver, so `demo` and `video` cross-compile the viewer as a Windows program and launch it through interop to use the Windows GPU driver. `setup` adds the Rust Windows target only on WSL2, and `gcc-mingw-w64-x86-64` is also required (doctor lists it). Video encoding still runs on the Linux side. With WSL1 or interop disabled, the Linux viewer is used with CPU rendering.

mise users also run `cargo run` directly. The project's `mise.toml` makes mise use the version in `rust-toolchain.toml`.

## Simulation

```sh
cargo run -- demo                      # 3D clinic with three firmware nodes (--no-firmware runs physics only). Click the door, box lid or staff badge (or press 1, 2, 3), click a batch box to act on that batch, click the terminal screen or press Tab for all stock and records. 4 toggles the relay, 5–8 inject faults, V changes the view, right-drag and wheel move the camera
cargo run -- demo scenarios/story.toml # about 2 minutes of main-line replay: check-in, outage, transport with lost contact, handover. Waits fast forward per caption
cargo run -- video film.mp4 scenarios/story.toml # about 1.5 minutes of demo film: runs and checks the firmware at 12.5×, then renders 1080p60 offline frame by frame. --reuse re-renders only
cargo run -- field                     # physical nodes: broker on LAN port 1883, other computers monitor at http://<host IP>:8080/
cargo run -- records --latest          # export host SQLite records (JSON lines)
cargo run -- accept                    # D2: three firmware nodes run the main scenario, about 50 seconds
cargo run -- sim scenarios/outage.toml # run a scenario headless, one JSON snapshot per line
cargo test                             # B1–B3 and host-side tests
```

The main scenario `scenarios/story.toml` follows one batch from the outage to the handover:

<p align="center">
  <img src="docs/images/outage.jpg" width="49%" alt="Outage: cooling stops, monitoring runs on battery">
  <img src="docs/images/loading.jpg" width="49%" alt="Transport: the batch goes into the box">
</p>
<p align="center">
  <img src="docs/images/offline-refused.jpg" width="49%" alt="Transport: box offline, checkout refused">
  <img src="docs/images/handover.jpg" width="49%" alt="Handover: the receiver accepts the batch">
</p>
<p align="center"><sub>Left to right, top to bottom: the power is cut and monitoring runs on battery, the batch goes into the box, checkout is refused while the box is offline, the receiver accepts the batch.</sub></p>

The scene model is generated with Blender 4.0. After editing `crates/viewer/blender/clinic.py`, rebuild `clinic.glb`:

```sh
cargo run -- assets
```

This syncs the model generator's Python dependencies from `uv.lock`, then rebuilds the model with headless Blender.

## Documents

- [Architecture](docs/architecture.md): responsibility boundaries, time synchronization, interface rules
- [Development plan](docs/plan.md): simulation base, acceptance items, settings and sources

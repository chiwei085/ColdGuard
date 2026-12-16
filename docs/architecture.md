# Architecture

## 1. Components

```
          Bevy (3D rendering)
             │ commands / state snapshots
          sim-core (heat, power, doors, staff, faults)
             │
          coordinator + virtual devices
             │ cosim-tcp ×3
          esp-emu ×3: fridge / carrier / inventory ──MQTT── Mosquitto
```

All components run on one Linux host. Synchronization in each time quantum involves only `sim-core`, the coordinator and esp-emu. Bevy is a separate process that only receives snapshots and sends commands. It takes no part in time synchronization.

## 2. Responsibility boundaries

| Component | Responsible for | Not responsible for |
|---|---|---|
| Firmware | Control, noise filtering, alarms, batch locking, communication, logging | Physics |
| Virtual devices | Converting physical quantities to and from I²C, UART and GPIO signals | Control decisions |
| sim-core | Evolving temperature, power, door, staff and fault state | Control decisions, bus formats |
| coordinator | Granting simulated time, connecting sim-core to the three nodes | Physics and control |
| Bevy | Showing state, taking user input | Storing or computing simulation state |

A scenario (`scenarios/*.toml`) can contain input `event` entries, `caption` entries for subtitles and camera views, and `check` entries that state expectations on what the firmware reports. Checks are judged by headless acceptance and do not affect the run. Off-site transport starts in the coordinator once the carrier reports departure, and sim-core advances the box position.

Rules:

1. sim-core does not depend on Bevy. It uses a fixed step and runs headless.
2. Faults may change only physical state, wiring or the network, never firmware variables. Fault injection lives on the simulator side, and the firmware has no back doors.
3. sim-core computes the thermal inertia of the glycol probe with a first-order filter. The firmware does not apply it again.
4. Firmware and simulator share only the pin map, bus addresses, register maps and frame formats. There is no simulator-specific firmware API, so the interface does not constrain the firmware language. The main firmware is written in C.
5. RFID uses a simplified UART or I²C reader model instead of a full MFRC522.

## 3. Time synchronization

Based on esp-emu's [esp_cosim.proto](https://github.com/espressif/esp-emulator/blob/main/proto/esp_cosim.proto).

1. The coordinator registers a `TimeClaim` for each node. Without a `TimeGrant`, the chip halts.
2. Each round grants 1 ms and waits for all three nodes to report `TimeWaiting` before advancing sim-core.
3. Pausing means no more grants.
4. Each node uses a single connection to hold the clock and answer devices. The coordinator answers bus requests synchronously while waiting for `TimeWaiting`, so inputs and replies have a fixed order.
5. esp-emu runs freely until its clock is taken over, so after takeover the coordinator power-cycles the chip through EN before timing starts. A phase offset under 1 ms remains after the restart.
6. A grant is a time increment. A chip reset sets its simulated time back to zero, but remaining grants and world time carry on, so sim-core time is authoritative.

Limits and mitigations:

| Limit | Mitigation |
|---|---|
| [#71](https://github.com/espressif/esp-emulator/issues/71): the clock-holding connection receives every GPIO broadcast, and a large quantum can deadlock | Use a 1 ms quantum. A single connection keeps reading the socket and never stops reading while waiting |
| esp-emu aborts if an I²C/SPI read goes unanswered for more than 5 seconds of real time | Virtual devices must answer every read. Simulated faults reply with NACK instead of staying silent |
| Network packets arrive in real time | Scenarios with networking are not guaranteed to be reproducible and are verified within tolerances |
| Too much fast forward distorts MQTT timeouts | Network scenarios are capped at about 12.5×: D2, recording and fast-forward segments of the demo. The demo also uses accelerated thermal parameters. Offline scenarios are not capped |

Reproducibility:

- Single node without networking: rerunning with the same input gives the same event order and content, with timing within 1 ms.
- Three nodes with MQTT: verified within time tolerances.

## 4. Firmware rules

- Sensing, control, alarms, logging and communication on each node run as separate tasks. Alarms have the highest priority and never wait on the network.
- Uses queues, mutexes, event groups, software timers and a watchdog.
- When the network is down, local alarms and logging keep running.

- The node name and broker port are stored in the `cfg` partition, and all nodes run the same firmware. Port 0 runs offline. Physical nodes also store the broker host, Wi-Fi SSID and password (`fridge 1883 10.42.0.1 <ssid> <password>`, newline terminated). Without them the node joins esp-emu's default AP.
- RFID UIDs starting with `04` are staff badges, all others are batch tags. A batch operation requires scanning that batch's tag first, and check-in binds the tag to the batch number.
- A batch location is fridge, quarantine, carrier, receiver or discard. The fridge node vouches for the first two and the carrier node for carrier. All carrier records must be delivered before receipt is confirmed.
- Records are written to the `log` partition and confirmed with an application ACK only after the host writes them to SQLite. Lock sequence numbers and stock are stored in NVS.

## 5. Fixed parameters

The system uses these fixed parameters:

| Item | Value |
|---|---|
| Sampling period | 1 s |
| Safe temperature | 2–8 °C |
| Cooling control | About 5 °C, with hysteresis |
| Freeze alarm | ≤ 0 °C, high priority |
| Door-open alarm | > 60 s |
| Heartbeat | 5 s. Marked offline after 3 consecutive misses |
| Messages | Carry a sequence number and checksum. Critical events need an ACK and are resent without one |

## 6. Physical model

The sim-core step is 1 ms, the same as the quantum. Initial temperature is 5 °C and ambient is 25 °C. The values below are engineering defaults that a scenario can override:

| Item | Fridge | Carrier |
|---|---|---|
| Heat capacity | 40 kJ/K | 10 kJ/K |
| Heat leak (closed / open) | 1.5 / 15 W/K | 0.1 / 2 W/K |
| Cooling power | 150 W | 0 (passive) |
| Probe time constant | 60 s | 60 s |

Air and contents are treated as a single heat capacity: `C·dT/dt = leak·(ambient − T) − cooling power`. Transport takes 60 s, and 3 batches arrive initially. Each node has a 10 Wh battery, 1 W load and 5 W charging. The carrier runs on battery only. Sensor faults affect only readings, not temperature.

# Development Plan

Report date: 2026-12-16. Status: reported.

The work was built in a single pass. First the simulation base: sim-core, time advancement and virtual devices. Then the existing esp-emu was attached to close the firmware loop and complete the three-node features. Each part was accepted when done, followed by demo polish and report preparation. The sections below state the development targets. Whether a target is met is decided by the acceptance results.

## 1. Simulation base and integration check

First build a simulation environment that runs headless on its own. sim-core manages heat, power, door and fault state, advances in fixed steps, and supports pause, reset, scenario input and state snapshots. Preset relay inputs verify cooling, warming with the door open, and cooling stopping on power loss. Rerunning from the same initial state with the same input gives the same result.

Next build the interface between the virtual devices and the coordinator, mapping temperature, battery, RFID and relay to I²C, UART and GPIO. At this stage test inputs drive the device signals. Control decisions are left to the firmware, and sim-core focuses on evolving physical state.

Once the base is ready, attach the existing esp-emu directly. A minimal C firmware reads I²C temperature and drives the relay GPIO, then MQTT is added. Integration is accepted through the D2 main line. See section 2 for the items.

## 2. Acceptance items

In one sentence: **B checks that the simulation base and interfaces match, D checks that the firmware completes the main line and the screen explains it.** B and D2 are judged automatically and headless, together finishing within 1 minute. D1 and D3 need a person to watch the screen.

| How to run | Covers |
|---|---|
| `cargo test` | B1–B3 and host-side unit tests |
| `cargo run -- accept` | D2 |
| `cargo run -- demo scenarios/story.toml` | D1, D3 visual check |

### B: Simulation base and interfaces

| ID | What | Pass criteria |
|---|---|---|
| B1 | Physics model runs cooling, open door and power loss | Temperature moves in the right direction and scenario thresholds are reached in time |
| B2 | Replay, pause, reset, fault injection | Same input gives the same state sequence, and invalid scenarios are rejected |
| B3 | Virtual devices respond per section 3 | TMP117 registers, battery gauge, RFID frames and sensor-lost NACK have the correct format |

### D: Screen and scenario

| ID | What | Pass criteria | Judged by |
|---|---|---|---|
| D1 | Operate the clinic in `demo` | All objects in section 4 are present, and positions, readings and operation results match the state | Visual |
| D2 | Three firmware nodes run the main scenario | Check-in of a single batch, outage, loss of contact after departure, and handover on arrival. All checks hold. Prints one `PASS` / `FAIL` line with measured values, plus recent events on failure | Automatic |
| D3 | Watch the full main line once | Per the list below | Visual |

There is only one scenario, `scenarios/story.toml`, shared by `demo`, D2 and the demo film. The captions' `video_speed` and `video_cut` set the pacing. `demo` fast forwards accordingly, capped at 12.5×. The film also cuts out the `video_cut` segments. D2 and recording always run at 12.5×, which covers any slower playback. Fast forward changes only playback speed. The firmware still runs every millisecond, and if any check fails no video is produced. Alarms and refusals outside the main line are exercised by hand in `demo`, without extra scenarios or automatic acceptance.

D3 checklist, ticked item by item while watching the main line:

1. Chapter cards at the top appear in order from 1 / 4 to 4 / 4.
2. After the outage the HUD shows battery and safe time. Cooling stops but readings keep updating.
3. During loading the same batch moves from the fridge into the box and never appears in both.
4. When contact is lost in transit, the last known value and pending upload count are shown, without pretending to keep updating.
5. After arrival and reconnection, upload progress is shown, and checkout is refused before receipt is confirmed.
6. Receipt requires entering a reason at the terminal first. The button is refused when it is blank.
7. After reset the initial scene is restored with no leftover markers or animations.

## 3. Settings and sources

Development proceeds directly with the settings below. Cold-chain handling follows CDC guidance, and sensor interfaces follow component datasheets. Control, battery and communication thresholds that have no common standard are listed as this project's engineering defaults and included in acceptance. The scope is limited to vaccines that require 2–8 °C refrigeration. Physics, sampling and business thresholds use simulated time, and so do heartbeat, offline and resend decisions. D2, recording and the demo cap waiting segments at about 12.5× to save time.

### Cold chain and control

| Item | Setting | Source |
|---|---|---|
| Safe range and target | Safe range 2–8 °C, control target 5 °C. Decisions use the glycol probe temperature with thermal inertia | CDC recommended refrigeration range and buffered probe. 5 °C is the midpoint [5] |
| Excursion and batch lock | Sample every 1 s. The first valid reading < 2 °C or > 8 °C raises an alarm, marks the batches in that storage unit Do Not Use, and records start and end, extremes and duration. The lock holds after returning to range, and unlocking requires recording the staff member and the reason | CDC requires quarantining excursion vaccines and consulting the manufacturer or health authority, and gives no general safe excursion duration. 1 s is the project sampling setting [6] |
| Freeze risk | A valid reading ≤ 0 °C raises a high-priority alarm immediately and stops cooling. Invalid readings or a lost sensor raise a separate sensor fault and refuse checkout | 0 °C is this project's risk alarm threshold, not the actual freezing point of every vaccine |
| Cooling hysteresis | On at ≥ 5.5 °C, off at ≤ 4.5 °C, unchanged in between. The relay starts off | Engineering default around 5 °C. A normal scenario confirms it does not switch too often and stays in 2–8 °C |
| Cooling failure | Alarm when mains is on, the door is closed and cooling has run for 300 s but the probe has dropped less than 0.2 °C. The window restarts whenever a condition breaks | Engineering default. Accepted with a normal cooling scenario and a zero-capacity cooling scenario, independent of the excursion alarm |
| Door left open | Alarm after the door is open more than 60 s | This project's engineering default |

### Power and transport

CDC recommends setting up an emergency transfer procedure in advance and handling power loss according to storage equipment performance and backup conditions [1]. A battery percentage alone cannot guarantee safety, so decisions below use estimated usable time. All time margins are project settings.

| Item | Setting |
|---|---|
| Backup power | After the fridge loses mains, cooling stops and the battery powers only monitoring and communication. The battery model computes remaining time from capacity in Wh and load in W. Low battery warns at ≤ 20% and escalates to an urgent alarm at ≤ 10% |
| Safe time estimate | The firmware estimates the warming slope from the last 60 s of valid temperatures and takes the smaller of the time to reach 8 °C and the remaining monitoring power time. When the slope cannot be estimated reliably it shows unknown and advises preparing transport. Safe time is 0 during an excursion. Model predictions are never used to release a batch |
| Transport trigger | Advise transport when estimated safe time ≤ expected loading and transport time + 15 min. The baseline scenario uses 5 min loading and 15 min travel, so it triggers at ≤ 35 min remaining |
| Departure conditions | Carrier valid temperature stays in 2–8 °C for 5 continuous minutes. Battery ≥ 20%, and both monitoring power and box hold time cover loading, travel and a 15 min margin. The receiver has confirmed it can accept. Departure is refused if any condition is unknown or unmet |
| Box hold time | The baseline carrier keeps cold passively, with the battery powering monitoring. Usable hold time comes from validated results of that box type in normal and high ambient scenarios. Before departure the more conservative result is chosen from the current box and ambient temperatures, and temperature is monitored throughout |
| Handover | Departure and arrival record batch, staff, time, temperature and box ID. After arrival the full temperature and handover records are checked first, and checkout is refused until confirmed |

### Devices, communication and records

| Item | Setting and source |
|---|---|
| ESP32-S3 pins | All nodes use the same map: I²C SDA=GPIO8, SCL=GPIO9. Relay=GPIO4 (active high), door switch=GPIO5 (pull-up, low means closed), mains present=GPIO6 (active high), buzzer=GPIO7 (active high). RFID UART1 TX=GPIO17, RX=GPIO18. Pins are chosen through the ESP32-S3 GPIO matrix, avoiding boot, flash/PSRAM and USB pins. Unused devices are not connected [2] |
| Temperature interface | TMP117 register interface, I²C 100 kHz, 7-bit address 0x48. Temperature register 0x00, 16-bit two's complement, MSB first, 0.0078125 °C per LSB. Readings before data ready are not valid temperatures. Configuration and status register behavior follows the datasheet [3] |
| Clock | Each node has a DS1672-compatible I²C clock at 0x68 with its own battery. Registers 0x00–0x03 hold a 32-bit seconds counter, LSB first. At boot the firmware waits for the next second tick to align, then stamps all records and the envelope `sim_time_ms` with this time. It does not reset on power loss or reboot. In simulation the counter is world time in seconds |
| Battery interface | Project virtual I²C device at 0x36. Register 0x00 returns uint16 charge (0–10000, in 0.01%), register 0x02 returns uint16 battery voltage (mV), both MSB first. This is a custom interface and does not claim compatibility with any specific fuel gauge |
| RFID frame | The simplified UART reader from the architecture, 9600 baud, 8N1. Each frame is STX 0x02, 8 ASCII hex UID characters, 2 ASCII hex XOR checksum characters, ETX 0x03. The checksum is the XOR of the 4 decoded UID bytes. Bad frames are dropped and logged. This is a project format |
| MQTT topics | `coldguard/v1/{node_id}/{telemetry,heartbeat,event,command,ack}`. node_id is one of fridge, carrier, inventory. Telemetry every 1 s, heartbeat every 5 s, offline after 3 missed heartbeats. Events, commands and ACKs use QoS 1, and commands are not retained. QoS 1 may duplicate, so receivers must deduplicate [4] |
| MQTT payload | JSON envelope with `version`, `node_id`, `boot_id`, `seq`, `sim_time_ms` (node clock time), `type`, `body`, `checksum`. body is a UTF-8 string of compact JSON, and checksum is the CRC-32/ISO-HDLC of that string's bytes. Values carry fixed units, and body also holds event fields such as batch and staff. Deduplicate by `(node_id, boot_id, seq)` |
| Event confirmation and upload | Write the node's persistent record first, then publish. The receiver sends an application ACK only after persisting, quoting the source boot_id and seq. Without an ACK, resend every 5 s. Keep records while offline and upload them in order on reconnect. Duplicate events are ACKed only, never executed twice. MQTT PUBACK does not replace application-level confirmation [4] |
| Persistence and capacity | Nodes use an append-only flash log of at least 4096 records, up to 256 bytes each, reserving 1 MiB of data space plus extra metadata space. A summary with min/max is saved every 60 s, and anomalies and handovers are saved immediately. The last 60 s of 1 Hz samples are kept in RAM and written as a critical record for upload on an excursion. The host stores what nodes actually report in SQLite, keeps it for at least 3 years and can export it. 3 years follows CDC [5] and does not mean keeping the full per-second history |
| Capacity exhaustion | Records the host has persisted and ACKed can be reclaimed. Unacknowledged critical events must never be overwritten. 1024 records are reserved for critical events. When space runs low, ordinary summaries stop first and an alarm is raised. When the critical area is exhausted, checkout and new transports are refused. The host database starts with 2 GiB reserved and grows with the data. No fixed space is claimed to cover any number of events |
| Work split | Work is split into simulation core / virtual devices and coordination / firmware and communication / scenarios and acceptance, joined through the interfaces in this section. Actual assignments are arranged within the group and are not a prerequisite for the technical settings |

### References

Accessed 2026-11-25.

1. [CDC — Vaccine Storage and Handling Toolkit (July 2026), storage, excursions and emergency handling](https://www.cdc.gov/vaccines/hcp/downloads/storage-handling-toolkit.pdf)
2. [Espressif — ESP32-S3 GPIO & RTC GPIO](https://docs.espressif.com/projects/esp-idf/en/stable/esp32s3/api-reference/peripherals/gpio.html)
3. [Texas Instruments — TMP117 datasheet, §7.5–7.6](https://www.ti.com/lit/ds/symlink/tmp117.pdf)
4. [OASIS — MQTT 3.1.1, §4.3 QoS and acknowledgement scope](https://docs.oasis-open.org/mqtt/mqtt/v3.1.1/os/mqtt-v3.1.1-os.html)
5. [CDC — Pink Book Chapter 5, temperature monitoring and record keeping](https://www.cdc.gov/pinkbook/hcp/table-of-contents/chapter-5-vaccine-storage-and-handling.html)
6. [CDC — Handling a Temperature Excursion, immediate quarantine and follow-up decisions](https://www.cdc.gov/vaccines/hcp/admin/storage/downloads/temperature-excursion-508.pdf)

## 4. Story and scene design

The scene shows how staff at a small clinic store, dispense and protect vaccines. Viewers should understand what is happening, and why staff take the next action, from the equipment, box positions, markers and operation feedback. Everything below is a build target, and completion is judged by D1–D3 acceptance.

### Space and required elements

The clinic has a refrigerated storage area, an inventory work area, a loading area and a transport route to the receiver. The open fridge door does not block the card reader or loading area. With the carrier lid open, the ice packs, probe and batches are visible. The receiver is shown as a separate location sign and handover area. It reuses the three-node architecture, with no extra firmware node and no live readings from unconnected devices.

| Area / object | Required elements and purpose |
|---|---|
| Vaccine fridge | Opening door, door switch, shelves, vaccine batches, glycol buffer probe and wiring. The front shows the 2–8 °C storage range, a numeric temperature, and cooling, mains/battery, network and alarm status |
| Vaccine batch | Each batch is its own object with a readable batch number and RFID tag that match the inventory terminal. One box or tray may represent a batch. Rows of unidentified decorative boxes do not stand in for real stock |
| Refrigerated quarantine | A marked quarantine basket or shelf inside the fridge. Affected batches first get a Do Not Use marker in place, and stay refrigerated after staff move them to quarantine. Returning to range does not remove the marker automatically |
| Inventory terminal | Screen, RFID read area and a recognizable staff badge. Staff identification is distinct from batch scanning. Shows batch number, location, status, operation result and staff. Review can open excursion records and enter a reason |
| Backup power | A recognizable monitoring battery module or bay, power cord and supply indicator. Mains for cooling is clearly distinct from battery for monitoring. On power loss it is visible that cooling stops while sensing, logging and alarms continue |
| Carrier and loading area | Opening lid, ice packs, temperature probe, battery/logger, readable box ID and batch slots. Shows box temperature, battery, departure conditions and in-transit status. No vaccines unrelated to stock are preloaded before loading |
| Departure and receiving area | Clear exit direction, receiving location, handover spot and usable RFID scan point. Shows per-batch scanning at departure and arrival, staff confirmation and waiting for receipt, so it is clear which batches are still in the box |

### Main story and visible results

The main line finishes loading while the vaccines can still be transported safely. Excursion and quarantine are a separate branch, so a locked batch is never released just to show transport. Door, temperature, battery and time thresholds follow section 3.

| Stage | Staff / environment event | Visible result in the scene |
|---|---|---|
| Normal operation | Staff identify themselves, scan batches in one by one, and dispense one of them | The batch enters the fridge or leaves stock. Terminal and physical position match, with time and staff shown |
| Door left open | After taking or placing vaccines the door stays open more than 60 s, then staff close it | Door angle matches the actual state, the device raises a recognizable door alarm, and closing the door clears it. Parameters must allow showing the door alarm before any excursion |
| Mains outage | The fridge loses mains | Cooling and non-essential lighting stop, monitoring runs on battery, and battery, safe time or unknown, and a keep-door-closed hint are shown |
| Prepare transport | The system advises transport, staff confirm the receiver and check the carrier | Shows whether box temperature, battery, stable time and usable time qualify. Missing conditions list refusal reasons, and departure is not shown |
| Loading and departure | Staff scan batches one by one, place transportable batches in a qualified carrier, close the lid and confirm departure | The batch moves from the fridge into the box, and location and handover records update. The whole box leaves along the route, marked in transit, with monitoring data still shown |
| Lost contact in transit | The network drops during transport, and someone tries to dispense a batch that cannot be verified | Lost contact and last update time are shown, and remote readings do not pretend to update. The box still shows local monitoring and logging, and the terminal clearly refuses the unverifiable checkout |
| Arrival and reconnection | The carrier reaches the receiving area, reconnects, and batches are scanned for handover | The box appears at the receiving spot, showing pending batches, departure/arrival staff and times, time out of storage and temperature records. Upload shows progress or completion, and checkout stays refused until receipt is confirmed |

Three more branches can be replayed independently:

| Branch | Visible result in the scene |
|---|---|
| Excursion and review | Affected batches show a Do Not Use marker and stay refrigerated, and checkout is refused. They stay locked after temperature recovers, and are released or discarded only after the records are viewed and staff and reason are recorded. Discard is never shown as a normal checkout |
| Cooling failure and freezing | Separately show cooling running without effective cooling, and a high-priority freeze alarm with cooling stopped. Alarms differ in text or icon, not just one shared red light |
| Departure conditions unmet | Separately show box temperature out of range, low battery and receiver not confirmed. After the attempt the box stays in place, batches do not enter transit, and the screen shows the matching reason |

### Models and state binding

The room, cabinets and decorations may be static models. Batches, doors and lids, power indicators, alarm markers and handover objects must be controlled independently:

- Each batch maps to an inventory record by a stable identifier and has a shelf slot, quarantine slot, in-box slot and handover slot. Initial object count, batch numbers and positions come from the initial stock.
- The carrier has a common parent node, so the body, lid, monitor and loaded batches move with the whole box while the lid still opens on its own. During transport it must not pass through the fridge, counters or cabinets.
- Object names and state bindings must trace back to a device or batch. Business identity is never taken from serial numbers generated by export tools.
- Location, handover and lock results follow the state the system has confirmed. While waiting for a reply the screen shows processing. On refusal the state stays as it was, and successful moves or automatic release are never played in advance.
- Bevy only presents snapshots and events and never decides on its own whether a batch is safe. Transport interpolation improves visuals only and does not change handover time, stock location or firmware decisions.
- Remote last-known state is distinguished from local devices still running. Lost contact, invalid readings and power off are marked separately, never shown as a normal green light or stale reading passing for current state.
- On pause, doors, lids, transport and transit progress stop. On reset, the previous scene's batch markers, handover state and unfinished animations are cleared and a consistent initial layout is restored.

### Views, operation and acceptance criteria

| Aspect | Pass criteria |
|---|---|
| Default framing | In the default 1600 × 900 window the fridge, carrier and terminal are recognizable, and key status is not covered by the UI. Moving closer or switching views makes batch numbers, box IDs and device information readable |
| Operation cues | Doors, lid, card reader and terminal show an outline or hint on hover and give feedback on click. Card read results distinguish staff from batches, and understanding does not depend on shortcuts or verbal explanation |
| Alarms and power | Alarms have text or an icon as well as color, distinguishing door open, excursion, freeze, sensor fault, power loss and lost contact. Battery percentage and power source are visible, and unknown safe time is never shown as zero or safe |
| Batch consistency | The same batch number never exists in both the fridge and the carrier. Object positions and records match after check-in, checkout, quarantine, loading and receipt, and Do Not Use does not disappear when a panel closes or temperature recovers |
| Transport visibility | Check, per-batch loading, lid closing, departure, transit and receipt each have a matching view. Refused departure never plays a successful move, and nothing is shown as usable before receipt |
| Auditable records | Simulated time, staff, batch number and box ID of key events can be viewed and checked against the screen and handover records. Upload after reconnection never duplicates boxes or repeats a handover |
| Replay | The D2 main line has a defined initial state, inputs, expected results and end condition, and can be rerun after reset. It is verified against the thresholds in section 3, and an animation finishing never replaces business acceptance |

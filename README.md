# DrainWatch

A Rust simulation and detector for blocked drains using water height and inflow.

In the supplied simulation, blockage began at hour 3.00 and the detector raised its blocked state at hour 3.45. The 27-minute delay is measured against the simulator’s known onset.

## Quickstart

Generate simulated readings and inspect how the blockage estimate and anomaly score respond.

```sh
cargo run --locked --quiet -- demo
```

Run `bash run.sh` for checks followed by the demo.

[Blockage detection](src/detect.rs) · [Command-line integration checks](tests/cli.rs)

## Demo output

![Blockage detection timing and routed peak flow in the simulated drain](docs/images/demo.png)

## Laboratory replay

On three independently recorded outlet obstructions, DrainWatch raised its BLOCKED alarm during two events. The slight obstruction went undetected. The severe trial also produced eight alarm starts outside the operator-marked interval.

| Valve obstruction | Marked onset (s) | Time to first BLOCKED | Outside-event alarm starts |
| --- | ---: | ---: | ---: |
| Slight | 14.3 | Missed | 0 |
| Medium | 14.2 | 2.6 s | 0 |
| Severe | 28.4 | 2.3 s | 8 |

The replay uses measured inlet flow (S2) and tank height (S6) at 10 Hz. A separate healthy trial, working_condition1, calibrates the effective outlet area to 0.00114027 m² from the median steady-flow ratio. The tank area stays at the simulator default of 0.5 m², an assumption for this rig. The anomaly-score baseline uses the first 100 readable windows in each trial, all before the marked onset. The alarm rule uses the original 55% blockage threshold and three consecutive windows.

A detection counts when a new BLOCKED interval begins during the operator's event flag. Every alarm start outside the flag counts as a false alarm, including during recovery. The flags were recorded manually. One pressurized, level-controlled laboratory rig and one trial per severity provide limited evidence for outdoor drains.

Reproduce from the repository root with Rust, curl and Python 3.11 or later. The script verifies the archive checksum and processes one trial at a time. [Mazzuto et al. dataset](https://doi.org/10.5281/zenodo.15977126) · [Experiment and sensor descriptions](https://doi.org/10.1016/j.dib.2025.112038) · [Replay script](benchmarks/lab_replay.py)

```sh
curl -fL https://zenodo.org/records/15977126/files/Data.zip -o Data.zip
uv run --no-project python benchmarks/lab_replay.py Data.zip
```

## The idea

A cheap sensor that only measures water height cannot tell "the drain is
blocked" from "it is raining harder". Add one more fact, how much water is
coming in, and it can:

```
tank balance   A * dh/dt = inflow - Cd * a * open * sqrt(2 g h)
solve for      open  = (inflow - A * dh/dt) / (Cd * a * sqrt(2 g h))
```

`open` is the fraction of the outlet that still works. When it falls while the
water climbs, the drain is clogging. An Isolation Forest then checks whether
the whole picture looks unlike the healthy start, and a separate Muskingum calculation shows how routing attenuates the inflow peak.

## Pipeline

```mermaid
flowchart LR
    A[Readings<br/>t, height, inflow] --> B[Sliding window]
    B --> C[Height, slope,<br/>mean inflow]
    C --> D[Orifice mass balance<br/>open fraction]
    D --> E[blockage = 1 - open]
    D --> F[Isolation Forest<br/>fitted on healthy start]
    E --> G{Sustained over<br/>threshold?}
    G -- 30% --> H[WATCH]
    G -- 55% --> I[BLOCKED]
    G -- no --> J[clear]
    F --> K[anomaly score]
    A --> L[Muskingum routing<br/>downstream peak]
```

## Try it

The demo simulates six hours of a tank with rain pulses. At 3 h the outlet
starts closing and ends 35% open:

```
   hours  height_m    open  blockage  anomaly  level
    2.58     0.079    100%        0%     0.43  clear
    3.01     0.141    100%        0%     0.49  clear
    3.43     0.299     46%       54%     0.66  WATCH
    3.86     0.638     35%       65%     0.64  BLOCKED

first WATCH   at 3.26 h
first BLOCKED at 3.45 h
true clog began at 3.00 h, flagged 27 min later
```

Rain pulses lift the water to 0.25 m with the drain healthy, and the estimate
stays at 100% open through all of them. Only the real clog moves it.

## Use it on your own readings

```bash
cargo run --release -- simulate --out readings.csv         # or bring your own
cargo run --release -- analyse readings.csv --tank-area 0.5 --orifice-area 0.002
```

CSV, header exactly `t,height_m,inflow_m3s`, time in seconds and strictly
increasing:

```
t,height_m,inflow_m3s
0,0.07950,0.0015000
10,0.08010,0.0015000
```

| Option | Default | |
|---|---|---|
| `--tank-area` | 0.5 | tank cross-section, m^2 |
| `--orifice-area` | 0.002 | outlet area, m^2 |
| `--cd` | 0.6 | discharge coefficient |
| `--window` | 12 | readings per estimate |
| `--baseline` | 200 | first windows assumed healthy |

## As a library

```rust
use drainwatch::{detect::{analyse, Config}, orifice::Drain, sim::{simulate, Scenario}};

let s = Scenario::standard(Some(3.0 * 3600.0));
let estimates = analyse(&simulate(&s), &s.drain, &Config::default())?;
```

Modules: `orifice` (the equation), `iforest`, `muskingum`, `detect`, `sim`,
`csv`, `rng`. No third-party crates.

## Limits, said plainly

- **Inflow must be known.** The balance needs it. A real deployment has to
  measure it, or take it from a rain gauge and catchment model. Without it the
  tool cannot tell clogging from heavy rain.
- **Outdoor performance is unmeasured.** The simulator and the laboratory replay exercise different conditions. Field deployments need site-specific geometry and threshold validation.
- **Runs on a computer, not yet on a microcontroller.** It is plain `std`
  Rust. Porting the same maths to an ESP32 with `no_std` is the next step.
- A tank, not a pipe network. One drain, one orifice.

## Layout

```
src/orifice.rs     the equation and the open-fraction solve
src/iforest.rs     Isolation Forest
src/muskingum.rs   flood routing with a stability check
src/detect.rs      windows, thresholds, hysteresis
src/sim.rs         synthetic tank with a clogging outlet
src/csv.rs         file format
src/main.rs        demo, simulate, analyse
tests/cli.rs       runs the real binary end to end
```

```bash
cargo test && cargo clippy --all-targets -- -D warnings
```

## Credit

The combination of an orifice equation, an Isolation Forest and Muskingum
routing on a small water-height sensor node comes from an open-source drain
monitoring project. drainwatch is an independent implementation written from
that description, with a simulator and tests added.

[MIT licence](LICENSE)

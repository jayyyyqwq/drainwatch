"""Replay the three VM3 trials in Mazzuto et al., Zenodo record 15977126."""

import csv
import hashlib
import json
import math
import subprocess
import sys
from pathlib import Path
from statistics import median
from tempfile import TemporaryDirectory
from zipfile import ZipFile


def recording(archive: ZipFile, name: str) -> dict:
    entry, = [p for p in archive.namelist() if p.endswith(f"/{name}.json")]
    return json.loads(archive.read(entry))


def run(path: Path) -> None:
    with path.open("rb") as source:
        if hashlib.file_digest(source, "md5").hexdigest() != "81b586542b2f3fb4e835e152e80ff45b":
            raise ValueError("Expected Data.zip from Zenodo record 15977126")
    with ZipFile(path) as archive, TemporaryDirectory() as tmp:
        healthy = recording(archive, "working_condition1")["Sensors"]
        area = median(q / 3600 / math.sqrt(2 * 9.81 * h / 1000)
                      for q, h in zip(healthy["S2"], healthy["S6"], strict=True))
        print(f"Effective outlet area: {area:.8f} m2")
        for severity in ("slight", "medium", "severe"):
            data = recording(archive, f"anomalyVM3_{severity}")
            meta, sensors = data["Simulation"], data["Sensors"]
            file = Path(tmp) / "readings.csv"
            with file.open("w", newline="") as stream:
                writer = csv.writer(stream)
                writer.writerow(("t", "height_m", "inflow_m3s"))
                for t, h, q in zip(meta["sim_time"], sensors["S6"], sensors["S2"], strict=True):
                    writer.writerow((t, h / 1000, q / 3600))
            labels = dict(zip(meta["sim_time"], meta["anomaly_time"], strict=True))
            marked = [t for t, active in labels.items() if active]
            if not marked or sum(bool(b) and not bool(a) for a, b in
                                 zip(meta["anomaly_time"], meta["anomaly_time"][1:])) != 1:
                raise ValueError("Expected one marked event per trial")
            result = subprocess.run(
                ["cargo", "run", "--locked", "--quiet", "--example", "replay", "--",
                 str(file), str(area)], check=True, capture_output=True, text=True)
            alerts = [float(line) for line in result.stdout.splitlines()]
            matched = [t for t in alerts if labels[t]]
            false_alarms = sum(not labels[t] for t in alerts)
            delay = f"{matched[0] - marked[0]:.1f}s" if matched else "miss"
            print(f"{severity}: onset {marked[0]:.1f}s, last marked {marked[-1]:.1f}s, "
                  f"first detection {delay}, outside-event alarm starts {false_alarms}")


if __name__ == "__main__":
    run(Path(sys.argv[1]))

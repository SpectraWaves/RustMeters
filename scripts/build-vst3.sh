#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --locked -p rustmeters-vst3
arch="$(uname -m)"
bundle="dist/RustMetersTap.vst3"
mkdir -p "$bundle/Contents/$arch-linux" "$bundle/Contents/Resources/licenses"
install -m755 "${CARGO_TARGET_DIR:-target}/release/librustmeters_vst3.so" "$bundle/Contents/$arch-linux/RustMetersTap.so"
cp LICENSE "$bundle/Contents/Resources/licenses/PROJECT-AGPL-3.0-only.txt"
cargo metadata --locked --format-version 1 --filter-platform "$(rustc -vV | sed -n 's/^host: //p')" | python3 -c '
import json,sys,pathlib,shutil
root=pathlib.Path("dist/RustMetersTap.vst3/Contents/Resources/licenses")
for p in json.load(sys.stdin)["packages"]:
    if p["name"] in ("vst3","com-scrape-types","rtrb"):
        for f in pathlib.Path(p["manifest_path"]).parent.iterdir():
            if f.is_file() and f.name.startswith(("LICENSE","NOTICE","COPYING")):
                shutil.copyfile(f, root/(p["name"]+"-"+f.name+".txt"))
'
tar -C dist -czf "dist/RustMetersTap-linux-$arch.tar.gz" RustMetersTap.vst3
echo "Built dist/RustMetersTap-linux-$arch.tar.gz"

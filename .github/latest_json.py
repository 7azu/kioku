#!/usr/bin/env python3
"""Writes latest.json, which the updater in kioku reads, from the .sig files of a release.

    latest_json.py <tag> <folder with the .sig files> > latest.json

Each signature belongs to the release asset of the same name without `.sig`.
The platform keys are the ones the Tauri updater looks for: `<os>-<arch>-<installer>`,
then `<os>-<arch>`. `linux-x86_64-bin` is kioku's own: the bare binary that
`install.sh` puts into ~/.local/bin, packed with gzip.
"""

import datetime
import json
import os
import sys
import urllib.parse

# end of the asset name -> platform keys it serves
KINDS = [
    (".AppImage", ["linux-x86_64", "linux-x86_64-appimage"]),
    (".deb", ["linux-x86_64-deb"]),
    (".rpm", ["linux-x86_64-rpm"]),
    ("-linux-x86_64.gz", ["linux-x86_64-bin"]),
    ("-setup.exe", ["windows-x86_64", "windows-x86_64-nsis"]),
]


def main() -> None:
    tag, folder = sys.argv[1], sys.argv[2]
    repo = os.environ.get("GITHUB_REPOSITORY", "7azu/kioku")
    platforms = {}
    for name in sorted(os.listdir(folder)):
        if not name.endswith(".sig"):
            continue
        asset = name.removesuffix(".sig")
        keys = next((keys for end, keys in KINDS if asset.endswith(end)), None)
        if keys is None:
            continue
        with open(os.path.join(folder, name), encoding="utf-8") as file:
            signature = file.read().strip()
        url = f"https://github.com/{repo}/releases/download/{tag}/{urllib.parse.quote(asset)}"
        for key in keys:
            platforms[key] = {"url": url, "signature": signature}

    missing = [key for _, keys in KINDS for key in keys if key not in platforms]
    if missing:
        sys.exit(f"latest.json: no signature for {', '.join(missing)}")

    now = datetime.datetime.now(datetime.timezone.utc).replace(microsecond=0)
    json.dump(
        {
            "version": tag.removeprefix("v"),
            "pub_date": now.isoformat().replace("+00:00", "Z"),
            "platforms": platforms,
        },
        sys.stdout,
        indent=2,
    )
    print()


if __name__ == "__main__":
    main()

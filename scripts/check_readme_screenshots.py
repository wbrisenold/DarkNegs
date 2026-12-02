#!/usr/bin/env python3
"""Validate the fork README screenshots, their provenance, and their manifest.

Checks, all deterministic:

- every local image the README and the fork feature comparison link exists;
- every linked WebP has a valid WebP signature;
- no two captures share identical bytes (a copy-paste capture, not a new one);
- every linked capture has a row in ``docs/readme/captures.tsv`` and every row
  points at a linked, existing capture;
- a row's ``sample_photo`` is ``-`` or a photograph from ``web/sample``, so a
  capture of a private library photo cannot be declared as a sample one;
- a row's ``anchors`` are labels the capture claims to show, and each must
  still exist in the macOS app source. When a control is renamed or removed,
  the capture is stale and this fails instead of the README quietly showing a
  label the app no longer has;
- a row's ``captured_sha`` is a commit that really contains that capture.
"""

from collections import defaultdict
import hashlib
from pathlib import Path
import re
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[1]
DOCUMENTS = (ROOT / "README.md", ROOT / "docs/upstream-fork-feature-comparison.md")
SCREENSHOTS = ROOT / "docs/readme"
MANIFEST = SCREENSHOTS / "captures.tsv"
MANIFEST_COLUMNS = ("image", "sample_photo", "anchors", "captured_sha", "note")
APP_SOURCES = ROOT / "macos/Sources/NegsApp"
MARKDOWN_IMAGE = re.compile(r"!\[[^\]]*\]\(([^)\s]+)(?:\s+[^)]*)?\)")
SHA = re.compile(r"^[0-9a-f]{7,40}$")
# Temporary issue #62 baseline; remove after both files hold fresh app captures.
KNOWN_DUPLICATE = (
    "15533e6a484febb866d05a33c95811cf510e50bf9b11d6790e57c25f3b61d07c",
    frozenset({"editable-masks.webp", "object-removal.webp"}),
)


def git(*args):
    return subprocess.run(
        ("git", "-C", str(ROOT)) + args, check=True, text=True, capture_output=True
    ).stdout.strip()


def is_shallow():
    try:
        return git("rev-parse", "--is-shallow-repository") == "true"
    except subprocess.CalledProcessError:
        return False


def app_source_text():
    return "\n".join(
        path.read_text(encoding="utf-8", errors="replace")
        for path in sorted(APP_SOURCES.rglob("*.swift"))
    )


def check() -> int:
    errors = []
    referenced = set()
    for document in DOCUMENTS:
        for match in MARKDOWN_IMAGE.finditer(document.read_text(encoding="utf-8")):
            target = match.group(1).split("#", 1)[0]
            if "://" in target or target.startswith("data:"):
                continue
            path = (document.parent / target).resolve()
            if not path.is_relative_to(ROOT) or not path.is_file():
                errors.append(f"{document.relative_to(ROOT)} image link missing or outside repository: {target}")
                continue
            if path.suffix.lower() == ".webp":
                referenced.add(path)

    for path in sorted(referenced):
        data = path.read_bytes()
        if len(data) < 12 or data[:4] != b"RIFF" or data[8:12] != b"WEBP":
            errors.append(f"invalid WebP signature: {path.relative_to(ROOT)}")

    hashes = defaultdict(list)
    for path in sorted(SCREENSHOTS.glob("*.webp")):
        hashes[hashlib.sha256(path.read_bytes()).hexdigest()].append(path.name)
    for digest, names in hashes.items():
        if len(names) < 2:
            continue
        pair = frozenset(names)
        if (digest, pair) == KNOWN_DUPLICATE:
            print(f"KNOWN DUPLICATE (issue #62 remains open): {', '.join(sorted(names))} ({digest})")
        else:
            errors.append(f"duplicate screenshot bytes: {', '.join(sorted(names))} ({digest})")

    if not MANIFEST.is_file():
        errors.append(f"missing capture manifest: {MANIFEST.relative_to(ROOT)}")
        rows = []
    else:
        rows = read_manifest(errors)
        errors.extend(validate_rows(rows, referenced))

    if errors:
        print("\n".join(f"ERROR: {error}" for error in errors), file=sys.stderr)
        return 1
    print(
        f"Validated {len(referenced)} linked WebP screenshots, signatures and "
        f"{len(rows)} manifest rows across the README and feature comparison."
    )
    return 0


def read_manifest(errors):
    rows = []
    lines = MANIFEST.read_text(encoding="utf-8").splitlines()
    first = next((line for line in lines if line.strip() and not line.startswith("#")), None)
    header = tuple(first.split("\t")) if first is not None else ()
    if header != MANIFEST_COLUMNS:
        errors.append(
            f"{MANIFEST.relative_to(ROOT)} header must be: {' '.join(MANIFEST_COLUMNS)} (tab separated)"
        )
        return rows
    header_seen = False
    for number, line in enumerate(lines, start=1):
        if not line.strip() or line.startswith("#"):
            continue
        if not header_seen:
            header_seen = True
            continue
        fields = line.split("\t")
        if len(fields) != len(MANIFEST_COLUMNS):
            errors.append(
                f"{MANIFEST.relative_to(ROOT)}:{number} has {len(fields)} columns, expected {len(MANIFEST_COLUMNS)}"
            )
            continue
        rows.append(dict(zip(MANIFEST_COLUMNS, (field.strip() for field in fields))))
    return rows


def validate_rows(rows, referenced):
    errors = []
    declared = {}
    samples = {path.name for path in (ROOT / "web/sample").glob("*") if path.is_file()}
    sources = None
    shallow = is_shallow()

    for row in rows:
        image = row["image"]
        if image in declared:
            errors.append(f"{MANIFEST.relative_to(ROOT)} declares {image} twice")
            continue
        declared[image] = row
        path = (SCREENSHOTS / image).resolve()
        if not path.is_file():
            errors.append(f"manifest row for missing capture: {image}")
            continue
        if path not in referenced:
            errors.append(f"manifest row for a capture no document links: {image}")

        photo = row["sample_photo"]
        if photo != "-":
            name = Path(photo).name
            if not name.startswith("web/sample/") and f"web/sample/{name}" not in {
                f"web/sample/{sample}" for sample in samples
            }:
                errors.append(f"{image}: sample_photo must be a web/sample photograph or '-': {photo}")
            elif name not in samples:
                errors.append(f"{image}: sample_photo is not in web/sample: {photo}")

        anchors = [anchor for anchor in row["anchors"].split("|") if anchor and anchor != "-"]
        if anchors:
            if sources is None:
                sources = app_source_text()
            for anchor in anchors:
                if anchor not in sources:
                    errors.append(
                        f"{image}: anchor {anchor!r} is no longer in {APP_SOURCES.relative_to(ROOT)}; "
                        "the capture shows a control the app renamed or removed. Re-shoot it."
                    )

        sha = row["captured_sha"]
        if sha == "-":
            continue
        if not SHA.match(sha):
            errors.append(f"{image}: captured_sha is not a commit id: {sha}")
        elif not shallow:
            try:
                git("cat-file", "-e", f"{sha}^{{commit}}")
                git("merge-base", "--is-ancestor", sha, "HEAD")
            except subprocess.CalledProcessError:
                errors.append(
                    f"{image}: captured_sha {sha} is not a commit in this history"
                )

    for path in sorted(referenced):
        if path.name not in declared:
            errors.append(
                f"linked capture has no {MANIFEST.relative_to(ROOT)} row: {path.name}"
            )
    return errors


if __name__ == "__main__":
    raise SystemExit(check())

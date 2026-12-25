#!/usr/bin/env python3
"""Diffs laid-out HTML mails between a baseline ref and the working tree.

Compares the grids of the corpus.py mails, then the rows the Preview draws of
them, and counts broken frames; exits 1 when any mail differs, as diff does.
"""

import argparse
from concurrent.futures import ThreadPoolExecutor
import dataclasses
import difflib
import os
import pathlib
import shutil
import subprocess
import sys

import broken_frames
import corpus

ROOT = corpus.ROOT
OUT = ROOT / "target" / "rendered-diff"
DEFAULT_COLS = "40,74,120"
# The layout process's own limit; past it the engine is taken to hang.
TIMEOUT_SECS = 5
BUILD_INPUTS = ("Cargo.toml", "Cargo.lock", "build.rs", "src", "cpp", "vendor")


@dataclasses.dataclass
class Change:
    cols: int
    summary: str
    # A (title, before, after) for each form that differs, as lines.
    diffs: list


@dataclasses.dataclass
class Binary:
    path: pathlib.Path
    # False for one older than the final rows.
    prints_final: bool


@dataclasses.dataclass
class Drawn:
    fits: bool
    # The final rows with their roles, and the counts of broken_frames; None
    # from a binary that prints no final rows.
    roles: list | None = None
    broken: dict | None = None


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def build_candidate():
    subprocess.run(["cargo", "build", "--release"], cwd=ROOT, check=True)
    return ROOT / "target" / "release" / "postal"


def build_baseline(ref, candidate):
    sha = git("rev-parse", "--short=12", ref)
    cached = OUT / f"base-{sha}"
    if cached.is_file():
        return sha, cached

    # Untracked files count: build.rs compiles every file in cpp/.
    dirty = git("status", "--porcelain", "--untracked-files=all", "--", *BUILD_INPUTS)
    if sha == git("rev-parse", "--short=12", "HEAD") and not dirty:
        return sha, candidate

    OUT.mkdir(parents=True, exist_ok=True)
    src_dir = OUT / f"src-{sha}"
    shutil.rmtree(src_dir, ignore_errors=True)
    src_dir.mkdir()

    # Export via git archive so building a baseline never writes to .git.
    archive = subprocess.Popen(["git", "archive", sha], cwd=ROOT, stdout=subprocess.PIPE)
    try:
        subprocess.run(["tar", "-x", "-C", str(src_dir)], stdin=archive.stdout, check=True)
        archive.stdout.close()
        if archive.wait() != 0:
            raise RuntimeError(f"git archive {sha} failed")

        target_dir = OUT / "target"
        env = {**os.environ, "CARGO_TARGET_DIR": str(target_dir)}
        subprocess.run(["cargo", "build", "--release"], cwd=src_dir, env=env, check=True)
        shutil.copy2(target_dir / "release" / "postal", cached)
    finally:
        shutil.rmtree(src_dir, ignore_errors=True)

    return sha, cached


def lay_out(binary, cols, html, *mode):
    """The layout process's stdout, or None when it failed or hung."""
    try:
        proc = subprocess.run(
            [str(binary), "__lay-out", *mode, str(cols)],
            input=html,
            capture_output=True,
            timeout=TIMEOUT_SECS,
        )
    except subprocess.TimeoutExpired:
        return None
    return proc.stdout if proc.returncode == 0 else None


def probe(path):
    return Binary(path, lay_out(path, 40, b"<p>x", "final") is not None)


def lines(printed):
    # Not splitlines, which also splits at characters a mail may hold.
    return printed.decode().removesuffix("\n").split("\n")


def draw(binary, cols, html):
    """The Drawn of `html`, or None when the layout failed."""
    if not binary.prints_final:
        text = lay_out(binary.path, cols, html, "text")
        return None if text is None else Drawn(lines(text)[0] == "fits")

    rows, roles = (lay_out(binary.path, cols, html, form) for form in ("final", "roles"))
    if rows is None or roles is None:
        return None
    fits, *rows = lines(rows)
    return Drawn(fits == "fits", lines(roles), broken_frames.count(rows))


def compare_grids(bins, cols, html):
    """The notes on how the two grids differ, and their diffs."""
    grids = [lay_out(b.path, cols, html) for b in bins]
    if grids[0] == grids[1]:
        return [], []
    if None in grids:
        return ["failed"], []

    # A baseline older than the text mode still compares, by bytes alone.
    texts = [lay_out(b.path, cols, html, "text") for b in bins]
    if None in texts:
        return ["bytes"], []

    before, after = (t.decode().splitlines() for t in texts)
    notes = []
    if before[0] != after[0]:
        notes.append(f"{before[0]}->{after[0]}")
    if len(before) != len(after):
        notes.append(f"lines:{len(before)}->{len(after)}")
    notes.append("text" if before != after else "style")
    return notes, [("grid", before, after)]


def compare_finals(before, after):
    """As compare_grids, for the final rows of two Drawn."""
    if before is None or after is None:
        return ([] if before is after else ["final failed"]), []

    notes = [
        f"{kind}:{was}->{after.broken[kind]}"
        for kind, was in before.broken.items()
        if was != after.broken[kind]
    ]
    if before.roles == after.roles:
        return notes, []
    return notes, [("final", before.roles, after.roles)]


def compare(bins, cols, html):
    """The Change between the two layouts of `html`, None when they are alike,
    and the Drawn of each binary."""
    notes, diffs = compare_grids(bins, cols, html)
    drawn = [draw(b, cols, html) for b in bins]
    if all(b.prints_final for b in bins):
        final_notes, final_diffs = compare_finals(*drawn)
        if final_diffs and not notes:
            notes = ["final"]
        notes += final_notes
        diffs += final_diffs
    return (Change(cols, " ".join(notes), diffs) if notes else None), drawn


def print_counts(bins, drawn):
    """What went wrong over all mails, baseline -> candidate."""
    sides = list(zip(*drawn))

    def arrow(label, texts):
        print(f"  {label}: {' -> '.join(texts)}")

    arrow("layouts that failed", (str(side.count(None)) for side in sides))
    sides = [[d for d in side if d is not None] for side in sides]
    arrow("mails that do not fit", (str(sum(not d.fits for d in side)) for side in sides))
    for kind in broken_frames.KINDS:
        texts = []
        for binary, side in zip(bins, sides):
            if not binary.prints_final:
                texts.append("?")
                continue
            counts = [d.broken[kind] for d in side]
            texts.append(f"{sum(counts)} in {sum(n > 0 for n in counts)} mails")
        arrow(kind, texts)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--base", help="baseline git ref (default: where the branch left origin/main)")
    parser.add_argument("--baseline", type=pathlib.Path, help="pre-built baseline binary")
    parser.add_argument("--candidate", type=pathlib.Path, help="pre-built candidate binary")
    parser.add_argument("--cols", default=DEFAULT_COLS, help=f"widths (default: {DEFAULT_COLS})")
    parser.add_argument("--cache", type=pathlib.Path, default=corpus.default_cache())
    parser.add_argument("--diff", action="store_true", help="print a text diff per change")
    parser.add_argument("--jobs", type=int, default=os.cpu_count() or 4)
    args = parser.parse_args()

    widths = [int(c) for c in args.cols.replace(",", " ").split()]
    cand_bin = args.candidate or build_candidate()
    if args.baseline:
        base_bin, base_label = args.baseline, str(args.baseline)
    else:
        base = args.base or git("merge-base", "origin/main", "HEAD")
        sha, base_bin = build_baseline(base, cand_bin)
        base_label = f"{base} ({sha})"

    bins = [probe(base_bin), probe(cand_bin)]
    mails = list(corpus.mails(args.cache))
    fixtures = sum(origin == "fixture" for origin, *_ in mails)
    print(f"baseline: {base_label}")
    print(f"corpus: {fixtures} fixtures, {len(mails) - fixtures} cached HTML mails")
    if not all(b.prints_final for b in bins):
        print("a binary older than the final rows: comparing by grid alone")

    changes = {}
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        for cols in widths:
            found = pool.map(lambda m: compare(bins, cols, m[3].encode()), mails)
            changed = 0
            drawn = []
            for (_, name, subject, _), (change, both) in zip(mails, found):
                drawn.append(both)
                if change is not None:
                    changed += 1
                    changes.setdefault((name, subject), []).append(change)
            print(f"cols {cols}: {changed} of {len(mails)} changed")
            print_counts(bins, drawn)

    print(f"total: {len(changes)} of {len(mails)} mails changed")
    for (name, subject), found in changes.items():
        details = ", ".join(f"{c.cols}c [{c.summary}]" for c in found)
        print(f"  {name}{f' — {subject[:60]}' if subject else ''}: {details}")
        if not args.diff:
            continue
        for c in found:
            for form, before, after in c.diffs:
                diff = difflib.unified_diff(
                    before,
                    after,
                    fromfile=f"{name}@{c.cols} {form} (base)",
                    tofile=f"{name}@{c.cols} {form} (head)",
                    lineterm="",
                )
                for line in diff:
                    print(f"    {line}")

    sys.exit(1 if changes else 0)


if __name__ == "__main__":
    main()

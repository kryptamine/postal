"""Counts the frames and rules a rendered View draws wrong."""

import re
import unicodedata

LEVEL = "─═┄"
SIDE = "│║┆"
JOINT = "├┤"
TOP_LEFT, TOP_RIGHT = "┌╭", "┐╮"
BOTTOM_LEFT, BOTTOM_RIGHT = "└╰", "┘╯"
CORNERS = set(TOP_LEFT + TOP_RIGHT + BOTTOM_LEFT + BOTTOM_RIGHT)
PIECES = CORNERS | set(LEVEL + SIDE + JOINT + "┬┴┼")
RUNS_ON = set(SIDE + JOINT + "┼")
# A border that a frame shares with its neighbour closes it with a joint.
ENDS_DOWN = set(BOTTOM_LEFT + BOTTOM_RIGHT + "┴")
ENDS_UP = set(TOP_LEFT + TOP_RIGHT + "┬")

UNJOINED = re.compile(f"[{SIDE}][{LEVEL}]+(?=[{SIDE}])")

KINDS = ("open frames", "rules against an edge", "rules with no joint")


def cells(row):
    """One character per terminal cell, so columns line up between rows."""
    out = []
    joined = False
    for c in row:
        if joined or unicodedata.category(c) in ("Mn", "Me", "Cf") or "\U0001f3fb" <= c <= "\U0001f3ff":
            # VS16 asks for the emoji look, two cells wide.
            if c == "\ufe0f" and out and out[-1] != "":
                out.append("")
            joined = c == "\u200d"
            continue
        out.append(c)
        if unicodedata.east_asian_width(c) in "WF":
            out.append("")
    return out


def edges(row, left, right):
    """The columns of the two corners of each level edge in `row`."""
    start = None
    for col, c in enumerate(row):
        if c in left and c:
            start = col
        elif start is not None and c in right and c:
            yield start, col
            start = None
        elif c not in PIECES or c in CORNERS:
            start = None


def closed(rows, left, right, ends):
    """Whether both sides under an edge meet a corner in `rows`, which start
    next to it. Text may stand over one side of a row, never over both."""
    going = {left, right}
    for row in rows:
        at = {col: row[col] if col < len(row) else " " for col in going}
        going -= {col for col, c in at.items() if c in ends}
        if not going:
            return True
        if not any(at[col] in RUNS_ON for col in going):
            return False
    return False


def open_frames(rows):
    count = 0
    for at, row in enumerate(rows):
        below = rows[at + 1 :]
        above = rows[:at][::-1]
        for left, right in edges(row, TOP_LEFT, TOP_RIGHT):
            count += not closed(below, left, right, ENDS_DOWN)
        for left, right in edges(row, BOTTOM_LEFT, BOTTOM_RIGHT):
            count += not closed(above, left, right, ENDS_UP)
    return count


def rules_against_an_edge(rows):
    def edge(row):
        return bool(row & CORNERS) and row <= PIECES

    def rule(row):
        return bool(row & set(LEVEL)) and row <= set(LEVEL + SIDE + JOINT)

    # The sides of a frame round a blank row are nothing on it.
    shown = [set(row) - {" ", "\xa0", ""} for row in rows]
    shown = [row for row in shown if row - set(SIDE)]
    count = 0
    for at, row in enumerate(shown):
        if not rule(row):
            continue
        around = [shown[at - 1] if at else None, shown[at + 1] if at + 1 < len(shown) else None]
        count += any(near is None or edge(near) or rule(near) for near in around)
    return count


def count(lines):
    rows = [cells(line) for line in lines]
    unjoined = sum(len(UNJOINED.findall(line)) for line in lines)
    return dict(zip(KINDS, (open_frames(rows), rules_against_an_edge(rows), unjoined)))

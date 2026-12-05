"""`lyrics.meter`: meter and rhyme of vocalised Arabic verses, with PyArud (MIT).

PyArud knows the 16 classical meters. Nabati (Gulf) poetry uses its own names, but its lines scan on the same feet,
so the check is "one meter and one rhyme letter per section", not the name of a Nabati meter. The text must carry
its short vowels: on plain text PyArud guesses (measured 21 Nov 2026: score 0.34 plain, 0.83 vocalised).
"""

from __future__ import annotations

from .rpc import ToolError, tool


@tool("lyrics.meter", network=False, cost="free", deterministic=True)
def meter(input: dict, ctx) -> dict:
    from pyarud import ArudhProcessor

    verses = input.get("verses")
    if not isinstance(verses, list) or not verses:
        raise ToolError(-32602, "verses must be a list of [first half, second half] pairs")
    p = ArudhProcessor()
    out = []
    for v in verses:
        if not (isinstance(v, list) and len(v) == 2 and all(isinstance(x, str) for x in v)):
            raise ToolError(-32602, "each verse is [first half, second half]")
        a = p.analyze_verse(v[0], v[1])
        q = a.qafiyah
        out.append(
            {
                "meter": a.meter_key,
                "meter_ar": a.meter_name_ar,
                # PyArud can pass 1.0 on a very short line; the core reads it as at most 1.
                "score": round(min(float(a.score or 0.0), 1.0), 3),
                "rawi": q.rawi if q else None,
            }
        )
    return {"artifacts": {}, "verses": out, "cost_usd": 0}

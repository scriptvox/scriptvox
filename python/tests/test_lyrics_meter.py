"""`lyrics.meter`: PyArud scans vocalised lines; plain text scans badly; a bad input is refused."""

import pytest
from scriptvox_worker.lyrics_meter import meter
from scriptvox_worker.rpc import ToolError


def test_a_classical_verse_scans_and_rhymes():
    r = meter({"verses": [["أَخِي جَاوَزَ الظَّالِمُونَ الْمَدَى", "فَحَقَّ الْجِهَادُ وَحَقَّ الْفِدَا"]]}, None)
    v = r["verses"][0]
    assert v["meter"] == "mutakareb" and v["score"] > 0.9 and v["rawi"] == "د"


def test_vocalised_dialect_scans_better_than_plain():
    voc = meter({"verses": [["وَايِدْ اشْتَقْتْ لَكْ وَايِدْ", "يَا اللِّي هَوَاكْ بْقَلْبِي يْزِيدْ"]]}, None)["verses"][0]
    plain = meter({"verses": [["شحالك يا بعد حيي", "عساك بخير"]]}, None)["verses"][0]
    assert voc["score"] >= 0.7 > plain["score"]


def test_bad_input_is_refused():
    for bad in [{}, {"verses": []}, {"verses": [["one half only"]]}]:
        with pytest.raises(ToolError):
            meter(bad, None)

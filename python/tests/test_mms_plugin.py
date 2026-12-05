"""The MMS plugin's word times and its check of the letters a model keeps. No model and no torch needed."""

import importlib.util
from pathlib import Path

PLUGIN = Path(__file__).parents[2] / "plugins/mms/scriptvox_mms/__main__.py"


def load():
    spec = importlib.util.spec_from_file_location("mms_plugin", PLUGIN)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def test_words_share_the_audio_by_their_letters():
    words = load().spread_words("aa bbbb aa", 8.0)
    assert [w["text"] for w in words] == ["aa", "bbbb", "aa"]
    assert [w["start"] for w in words] == [0.0, 2.0, 6.0]
    assert all(w["end"] > w["start"] for w in words)
    assert words[-1]["end"] <= 8.0


class Tok:
    normalize = True

    def get_vocab(self):
        return {c: i for i, c in enumerate("abcdeẹ ")}

    def normalize_text(self, text):
        return text.lower()


def test_letters_and_marks_outside_the_vocabulary_are_counted_as_lost():
    kept = load().kept_letters
    assert kept(Tok(), "Abc de") == (5, 5)
    # A digit is not a letter; a q and a combining grave are, and the model has neither.
    assert kept(Tok(), "ab q 12 è") == (3, 5)


def test_a_letter_the_model_lacks_is_said_as_its_nearest():
    fit = load().fit_to_vocab
    vocab = set("abcdei' ")
    assert fit("àbc", vocab) == ("abc", 1)
    assert fit("Aʼa", vocab) == ("A'a", 1)
    assert fit("abc", vocab) == ("abc", 0)
    # Nothing near it: the letter stays, and the tokenizer drops it (counted as lost by kept_letters).
    assert fit("q", vocab) == ("q", 0)

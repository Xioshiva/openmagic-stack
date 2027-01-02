#!/usr/bin/env python3
"""How good the cards of a set are for people, worked out from the public data of 17Lands.

    python3 tools/draft_sets.py --people CODE    does it and keeps the numbers in the set

It needs `pip install polars numpy` and about 4 GB of memory. The files have some hundred megabytes for each set. They are
kept where tools/cards.py keeps its downloads, never in the repository.

17Lands offers these files for everybody under CC BY 4.0: https://www.17lands.com/public_datasets. Whoever uses them names
17Lands, which is what CREDIT is for. The other pages of 17lands.com are not for programs, so take nothing from there.

What win rates say, and what they don't (docs/DRAFT.md has more):
- A card looks good if good players take it, or if it is played in long games or in a strong colour. So we don't compare the
  win rates of cards. We ask how much more a deck wins for each copy, given all its other cards, who plays it and how well.
- Nobody knows the win rate of a card that is hardly played, and the few who play it have a deck for it. Until the games say
  something else, it is as good as others that good players take as early and play as often.
"""
import urllib.request

import cards

SOURCE = "https://data.17landscapes.com/analysis_data/{0}_data/{0}_data_public.{1}.PremierDraft.csv.gz"
CREDIT = ("Worked out from the public data sets of 17Lands.com (https://www.17lands.com/public_datasets, CC BY 4.0) and changed. "
          "17Lands has no part in it.")
BASICS = {"Plains", "Island", "Swamp", "Mountain", "Forest"}
RANKS = ["bronze", "silver", "gold", "diamond", "mythic"]

# The result of a game is also in the win rate of its player. With fewer games than this, it shows.
GAMES = 50
# Who picks well: at least as many games, and as many of them won.
GOOD = (100, 0.6)
# How much the picks count against the games: as if each card had been in about 4,800 more games.
DOUBT = 1200.0
# As in the example `measure`, which rates the cards for bots.
SCALE, USUAL = 60.0, 0.9


def downloaded(kind, code):
    path = cards.DATA / "draft/17lands" / f"{kind}.{code}.csv.gz"
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        part = path.with_suffix(".part")
        request = urllib.request.Request(SOURCE.format(kind, code.upper()), headers={"User-Agent": "card-converter/1.0"})
        with urllib.request.urlopen(request) as answer, open(part, "wb") as out:
            while block := answer.read(1 << 20):
                out.write(block)
        part.rename(path)
    return path


def regression(x, y, doubt, start):
    """A logistic regression. `doubt` says for each column how hard it is to move away from `start`."""
    import numpy as np
    b = start.copy()
    for _ in range(6):
        p = 1 / (1 + np.exp(-(x @ b.astype(np.float32))))
        slope = x.T @ (y - p) - doubt * (b - start)
        curve = (x * (p * (1 - p))[:, None]).T @ x
        b += np.linalg.solve(curve.astype(float) + np.diag(doubt), slope)
    return b, np.diag(curve)


def games(code):
    """Each game: what is known about it besides the cards, how many of each card were in the deck, and who won."""
    import numpy as np
    import polars as pl
    path = downloaded("game", code)
    decks = [c for c in pl.read_csv(path, n_rows=1).columns if c.startswith("deck_") and c[5:] not in BASICS]
    about = ["won", "on_play", "rank", "num_turns", "user_n_games_bucket", "user_game_win_rate_bucket"]
    data = pl.read_csv(path, columns=about + decks, schema_overrides={**dict.fromkeys(about, pl.String), **dict.fromkeys(decks, pl.Int8)})
    number = [pl.col(c).cast(pl.Float32, strict=False) for c in about[3:]]
    data = data.with_columns(number).filter((pl.col("user_n_games_bucket") >= GAMES) & (pl.col("num_turns") >= 2))
    yes = {c: (data[c].str.to_lowercase() == "true").to_numpy() for c in ("won", "on_play")}
    skill = data["user_game_win_rate_bucket"].fill_null(0.54).to_numpy().clip(0.3, 0.8)
    rank = data["rank"].fill_null("").to_numpy()
    there = data.select(pl.col(decks).cast(pl.Float32)).fill_null(0).to_numpy()
    more = (there.sum(1) - 23).clip(-3, 3)
    known = [np.ones(len(data)), yes["on_play"], np.log(skill / (1 - skill)), more, abs(more), *(rank == r for r in RANKS)]
    return np.stack(known, 1).astype(np.float32), there, yes["won"].astype(np.float32), [c[5:] for c in decks]


def picks(code, names):
    """When good players take a card, and how often they play it then, as numbers that a regression can use."""
    import numpy as np
    import polars as pl
    columns = ["pick", "pick_number", "pick_maindeck_rate", "user_n_games_bucket", "user_game_win_rate_bucket"]
    data = pl.read_csv(downloaded("draft", code), columns=columns, infer_schema_length=100_000, null_values=["", "None"])
    data = data.filter((pl.col("user_n_games_bucket") >= GOOD[0]) & (pl.col("user_game_win_rate_bucket") >= GOOD[1]))
    found = data.group_by("pick").agg(pl.col("pick_number").mean(), pl.col("pick_maindeck_rate").mean()).rows()
    found = {name: (at, played) for name, at, played in found}
    at, played = np.array([found.get(name, (13, 0)) for name in names], dtype=float).T
    at = (at - 5) / 3
    return np.stack([np.ones(len(names)), at, at**2, played, played**2], 1)


def people(code, wanted):
    """The ratings of these cards, on the same scale as those for the bots."""
    import numpy as np
    known, there, won, names = games(code)
    k, n = known.shape[1], len(names)
    x = np.concatenate([known, there], 1)
    print(f"{code}: {len(won)} games")

    def fit(doubt, start):
        b, seen = regression(x, won, np.r_[np.full(k, 0.01), np.full(n, doubt)], np.r_[np.zeros(k), start])
        return b[k:], seen[k:]

    alone, seen = fit(50.0, np.zeros(n))
    # What the picks say about a card is learned from those that were played a lot.
    weight = np.where(seen > 300, seen / (seen + 600), 0) ** 0.5
    about = picks(code, names)
    says = np.linalg.lstsq(about * weight[:, None], alone * weight, rcond=None)[0]
    worth, _ = fit(DOUBT, (about @ says).clip(-0.12, 0.12))

    worth = {name if name in wanted else name.split(" // ")[0]: w for name, w in zip(names, worth)}
    if missing := [name for name in wanted if name not in worth]:
        print("17Lands has no", ", ".join(missing))
    worth = {name: worth[name] for name in wanted if name in worth}
    middle = sum(worth.values()) / len(worth)
    return {name: round(USUAL + SCALE * float(w - middle), 1) for name, w in worth.items()}

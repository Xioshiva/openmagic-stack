"""A group that the text comes back to: "Destroy all creatures. They can't be
regenerated." These are the ones from before, not everything that is like them by
then (rule 611.2c), so they are picked once: `{"pick": {"from": ..., "all": true}}`."""
import json

from words import Unsupported


def mention(s, c):
    """The words are about this group once more."""
    if isinstance(s, dict) and ("each" in s or "except" in s) and s not in c.again:
        c.again.append(s)
    return s


def put(x, old, new):
    if x == old:
        return new
    if isinstance(x, list):
        return [put(y, old, new) for y in x]
    return {k: put(v, old, new) for k, v in x.items()} if isinstance(x, dict) else x


def lists(x):
    """Every list of instructions, the outer ones first."""
    if isinstance(x, list) and x and all(isinstance(y, dict) and len(y) == 1 for y in x):
        yield x
    for y in (x if isinstance(x, list) else x.values() if isinstance(x, dict) else ()):
        yield from lists(y)


def settle(effects, c):
    for s in c.again:
        text = json.dumps(s)
        for home in lists(effects):
            at = [i for i, e in enumerate(home) if text in json.dumps(e) and '"enters_with"' not in json.dumps(e)]
            if len(at) < 2 or not all(names(e) for e in home):
                continue
            first, end = at[0], at[-1] + 1
            part = json.dumps(home[first:end])
            if '"picked"' in part or '"pick"' in part or '"last"' in json.dumps(home[first]) or "whom" in text or '"last"' in text:
                raise Unsupported("the same group: " + text)
            home[first:end] = [{"pick": {"from": s, "all": True}}] + put(home[first:end], s, "picked")
            break
    return effects


# What is no instruction, but looks like a list of them.
def names(e):
    return next(iter(e)) not in ("type", "controller", "add_pt", "add_keyword", "rule", "at_least", "mana")

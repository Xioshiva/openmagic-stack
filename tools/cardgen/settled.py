"""Targets that are only chosen if a cost was paid: "Return target nonland permanent
to its owner's hand. If this spell was kicked, it also deals 4 damage to target
player" (rules 601.2c, 702.33f, 702.174m)."""
COSTS = {"paid", "cast_as", "times_paid"}


def of_cost(cond):
    """Whether what the player pays for decides it."""
    if cond == "kicked":
        return True
    if not isinstance(cond, dict):
        return False
    if "not" in cond:
        return of_cost(cond["not"])
    if "at_least" in cond:
        a, b = cond["at_least"]
        return isinstance(a, dict) and set(a) <= COSTS and isinstance(b, int)
    return bool(cond) and set(cond) <= COSTS


def uses(x, under, found):
    """Where each target is used: the conditions around it."""
    if isinstance(x, list):
        for y in x:
            uses(y, under, found)
    elif isinstance(x, dict):
        if "if" in x and isinstance(x["if"], dict) and of_cost(x["if"].get("is")):
            e = x["if"]
            uses(e.get("then"), [*under, (e["is"], True)], found)
            uses(e.get("else"), [*under, (e["is"], False)], found)
            return
        if isinstance(x.get("targets"), list):
            return  # an ability with its own targets
        for k, v in x.items():
            if k in ("target", "targets", "damage_divided") and isinstance(v, int):
                found.setdefault(v, []).append(under)
            else:
                uses(v, under, found)


def chosen(n):
    """How many targets there are if they are chosen at all."""
    if isinstance(n, dict) and "if" in n and of_cost(n["if"]["is"]) and 0 in (n["if"]["then"], n["if"]["else"]):
        return n["if"]["else"] if n["if"]["then"] == 0 else n["if"]["then"]
    return n


def without_empty(effects):
    """Leaves out conditions under which nothing happens."""
    for e in effects:
        for v in e.values() if isinstance(e, dict) else ():
            for k in ("do", "then", "else"):
                if isinstance(v, dict) and isinstance(v.get(k), list):
                    v[k] = without_empty(v[k])
    return [e for e in effects if not (isinstance(e, dict) and "if" in e and not e["if"].get("then") and not e["if"].get("else"))]


def settle(body):
    """Says in the targets which of them are chosen only then."""
    if body.get("effects"):
        body["effects"] = without_empty(body["effects"])
    for b in [body, *body.get("modes", [])]:
        found = {}
        uses(b.get("effects", []), [], found)
        for i, t in enumerate(b.get("targets", [])):
            all_ = found.get(i)
            both = [u for u in (all_ or [[]])[0] if all(u in v for v in all_ or [[]])]
            for cond, is_so in both:
                for k in ("min", "max"):
                    n = t.get(k, 1)
                    t[k] = 0 if n == 0 else {"if": {"is": cond, "then": n if is_so else 0, "else": 0 if is_so else n}}
    return body

"""Mathelier's calculator, table and graphs in scripts.

get("a")               a variable, or a column of the table as a list
put("a", 5)            sets a variable of the calculator to a number or list
plot([1, 2, 3])        a line through points; also plot(x, y)
scatter(x, y)          separate points
graph(f, -5, 5)        the curve of a function
show()                 finishes the picture and starts a new one
"""

import json
import math
import numbers

import _host

__all__ = ["get", "put", "plot", "scatter", "graph", "show"]

_LIMIT = 5000
_values = None
_series = []


def _all_values():
    global _values
    if _values is None:
        _values = json.loads(_host.values())
    return _values


def get(name):
    values = _all_values()
    if name in values:
        value = values[name]
        return list(value) if isinstance(value, list) else value
    known = ", ".join(sorted(values)) or "none"
    raise KeyError(f"no variable or column {name!r} with a value; there are: {known}")


def _expression(value):
    if isinstance(value, bool) or not isinstance(value, numbers.Real):
        raise TypeError(f"only real numbers and lists of them can be stored, not {type(value).__name__}")
    if isinstance(value, numbers.Rational):
        top = str(value.numerator)
        return top if value.denominator == 1 else f"{top}/{value.denominator}"
    value = float(value)
    if not math.isfinite(value):
        raise ValueError(f"{value} can't be stored")
    return repr(value)


def put(name, value):
    if not isinstance(name, str) or not name.isascii() or not name.isidentifier():
        raise ValueError(f"{name!r} isn't a variable name")
    if isinstance(value, numbers.Number):
        text = _expression(value)
    else:
        value = list(value)
        text = "[" + ",".join(map(_expression, value)) + "]"
    _host.event(json.dumps({"type": "put", "name": name, "value": text}))
    _all_values()[name] = value


def _add(x, y, line, label):
    if y is None:
        y = list(x)
        x = range(len(y))
    x, y = [float(v) for v in x], [float(v) for v in y]
    if len(x) != len(y):
        raise ValueError(f"x has {len(x)} values and y has {len(y)}")
    if sum(len(s["points"]) for s in _series) + len(x) > _LIMIT:
        raise ValueError(f"a picture holds at most {_LIMIT} points")
    ok = math.isfinite
    points = [[a, b] if ok(a) and ok(b) else None for a, b in zip(x, y)]
    _series.append({"points": points, "line": line, "label": str(label) if label is not None else ""})


def plot(x, y=None, label=None):
    _add(x, y, True, label)


def scatter(x, y=None, label=None):
    _add(x, y, False, label)


def graph(f, a=-10, b=10, label=None, points=400):
    points = max(2, int(points))
    xs = [a + (b - a) * i / (points - 1) for i in range(points)]
    ys = []
    for x in xs:
        try:
            ys.append(float(f(x)))
        except (ValueError, ZeroDivisionError, OverflowError, TypeError) as e:
            if isinstance(e, TypeError) and not isinstance(f(x), complex):
                raise
            ys.append(math.nan)
    _add(xs, ys, True, label)


def show():
    if _series:
        _host.event(json.dumps({"type": "plot", "series": _series}))
        _series.clear()

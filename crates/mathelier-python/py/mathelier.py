"""Mathelier's calculator, table and graphs in scripts.

get("a")               a variable, or a column of the table as a list
get("f")               a function of the calculator: f = get("f"); f(2)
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
_functions = None
_series = []


def _all_values():
    global _values
    if _values is None:
        _values = json.loads(_host.values())
    return _values


class _Function:
    """A function of the calculator, for real numbers."""

    def __init__(self, name, params, body):
        self.__name__ = name
        self._params = params
        self._body = body

    def __repr__(self):
        return f"{self.__name__}({', '.join(self._params)}) = {self._body}"

    def __call__(self, *arguments):
        name, count = self.__name__, len(self._params)
        if len(arguments) != count:
            raise TypeError(f"{name}() takes {count} number{'s' if count > 1 else ''}, not {len(arguments)}")
        for a in arguments:
            if isinstance(a, bool) or not isinstance(a, numbers.Real):
                raise TypeError(f"{name}() takes real numbers, not {type(a).__name__}")
        arguments = [float(a) for a in arguments]
        shown = f"{name}({', '.join(f'{a:g}' for a in arguments)})"
        if not all(map(math.isfinite, arguments)):
            raise ValueError(f"{shown} has no value")
        answer = json.loads(_host.call(name, json.dumps(arguments)))
        if "error" in answer:
            raise RuntimeError(f"{name}() can't be calculated in a script: {answer['error']}")
        if answer["value"] is None:
            raise ValueError(f"{shown} has no real value")
        return answer["value"]


def _all_functions():
    global _functions
    if _functions is None:
        _functions = {n: _Function(n, f["params"], f["body"]) for n, f in json.loads(_host.functions()).items()}
    return _functions


def get(name):
    values = _all_values()
    if name in values:
        value = values[name]
        return list(value) if isinstance(value, list) else value
    functions = _all_functions()
    if name in functions:
        return functions[name]
    known = ", ".join(sorted([*values, *functions])) or "none"
    raise KeyError(f"no variable, function or column {name!r} with a value; there are: {known}")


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
    _host.define(name, text)
    if name not in _all_functions():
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

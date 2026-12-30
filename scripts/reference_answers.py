#!/usr/bin/env python3
"""Writes crates/mathelier-core/tests/answers.jsonl: calculations and their
answers according to mpmath and SymPy, for the test `answers`.

    pip install mpmath sympy && scripts/reference_answers.py [seed]

Other seeds try other calculations; the repository keeps those of seed 1."""
import json
import random
import sys
from pathlib import Path

import mpmath as M
import sympy as S
from mpmath import mpf

M.mp.dps = 30
R = random.Random(int(sys.argv[1]) if len(sys.argv) > 1 else 1)
X, K = S.Symbol("x"), S.Symbol("k", integer=True)
POINTS = [0.31, 0.77, -0.42, 1.63, -1.27, 2.71, -2.9, 3.87]
lines = []
r = R.randint
NAMES = {**{n: getattr(M, n) for n in "sin cos tan asin acos atan sinh cosh tanh exp sqrt".split()},
         "ln": M.log, "abs": abs, "pi": M.pi, "i": M.mpc(0, 1)}


def value(text, **variables):
    return eval(text.replace("^", "**"), {"__builtins__": {}}, {**NAMES, **variables})


def text(e):
    return str(e).replace("**", "^").replace(" ", "").replace("log(", "ln(").replace("oo", "infinity")


def plain(v):
    v = M.mpmathify(v) if not isinstance(v, S.Basic) else S.N(v, 25)._to_mpmath(90)
    assert abs(M.im(v)) < 1e-20, v
    return float(M.re(v))


def add(line, *values, **more):
    lines.append({"input": line, "values": [plain(v) for v in values], **more})


def flat(m):
    return [v for row in m.tolist() for v in row]


def matrix(rows, columns):
    return S.Matrix(rows, columns, lambda *_: r(-6, 6))


def numbers():
    a, b, m, p = r(1, 10**6), r(1, 5000), r(2, 40), r(10**4, 10**7)
    add(f"irem({a},{b})", a % b)
    add(f"gcd({a * 6},{b * 6})", S.gcd(a * 6, b * 6))
    add(f"lcm({a},{b})", S.lcm(a, b))
    add(f"nextprime({p})", S.nextprime(p))
    add(f"euler({b})", S.totient(b))
    add(f"powmod({b + 1},{a},{p})", pow(b + 1, a, p))
    add(f"comb({m},{m // 3})", S.binomial(m, m // 3))
    q, s = S.Rational(r(-99, 99), r(1, 99)), S.Rational(r(1, 99), r(1, 99))
    add(f"({q})*({s})-({s})^3/({q + 100})", q * s - s**3 / (q + 100))


def matrices():
    n = r(2, 4)
    a, b = matrix(n, n), matrix(n, n)
    add(f"det({text(a.tolist())})", a.det())
    add(f"{text(a.tolist())}*{text(b.tolist())}", *flat(a * b))
    add(f"{text(a.tolist())}^3", *flat(a**3))
    wide = matrix(2, 4)
    add(f"rref({text(wide.tolist())})", *flat(wide.rref()[0]))
    if a.det() != 0:
        add(f"inv({text(a.tolist())})", *flat(a.inv()))
        add(f"linsolve({text(a.tolist())},{text(b.col(0).T.tolist()[0])})", *a.LUsolve(b.col(0)))


def functions():
    v = mpf(r(-300, 300)) / 100
    for f in ("sin", "cos", "tan", "atan", "exp", "sinh", "tanh"):
        add(f"{f}({M.nstr(v, 5)})", NAMES[f](v))
    add(f"ln({M.nstr(abs(v) + 1, 5)})", M.log(abs(v) + 1))
    d = mpf(r(-7200, 7200)) / 10
    if abs(M.cos(M.radians(d))) > 1e-3:
        for f in ("sin", "cos", "tan"):
            add(f"{f}({M.nstr(d, 6)})", NAMES[f](M.radians(d)), degrees=True)
    q = mpf(r(-99, 99)) / 100
    for f in ("asin", "acos", "atan"):
        add(f"{f}({M.nstr(q, 3)})", M.degrees(NAMES[f](q)), degrees=True)
    z, w = M.mpc(r(-9, 9), r(1, 9)), M.mpc(r(1, 9), r(-9, 9))
    write = lambda z: f"({int(z.real)}+({int(z.imag)})*i)"
    add(f"re({write(z)}/{write(w)})", (z / w).real)
    add(f"abs({write(z)}*{write(w)})", abs(z * w))
    add(f"arg({write(z)})", M.arg(z))


def limits_and_sums():
    w, z = r(1, 5), r(1, 5)
    for e, at in R.sample([
        (S.sin(w * X) / (z * X), 0), ((1 - S.cos(w * X)) / X**2, 0), ((1 + S.Rational(w, z) / X) ** X, S.oo),
        ((S.exp(w * X) - 1) / S.sin(z * X), 0), ((w * X**2 + 1) / (z * X**2 + X), S.oo), (S.log(X) ** w / X, S.oo),
        (S.sqrt(X**2 + w * X) - X, S.oo), ((X**z - 1) / (X**w - 1), 1), ((S.tan(w * X) - w * X) / X**3, 0),
    ], 3):
        add(f"limit({text(e)},x,{text(at)})", S.limit(e, X, at))
    n = r(5, 40)
    e = R.choice([K**2 + w * K, K**3, S.Rational(1, 2) ** K, 1 / (K * (K + 1)), K * 2**K, (-1) ** K * K])
    add(f"sum({text(e)},k,1,{n})", sum(e.subs(K, i) for i in range(1, n + 1)))
    e = R.choice([S.Rational(w, w + z) ** K, 1 / K ** (w + 1), K * S.Rational(1, z + 1) ** K])
    add(f"sum({text(e)},k,1,infinity)", S.summation(e, (K, 1, S.oo)))


def linear():
    return f"({r(1, 6)}*x+({r(-5, 5)}))"


def polynomial(degree):
    return "+".join(f"({r(-5, 5) or 1})*x^{k}" for k in range(degree + 1))


def integrals():
    f = R.choice([
        lambda: polynomial(3), lambda: f"({linear()})/(x^2+{r(1, 5)})", lambda: f"{linear()}*exp({r(1, 3)}*x)",
        lambda: f"{linear()}*sin({r(1, 5)}*x+1)", lambda: f"x^{r(1, 4)}*ln(x+4)", lambda: f"sqrt(x^2+{r(1, 9)})",
        lambda: f"sin(x)^{r(2, 5)}", lambda: f"cos({r(1, 4)}*x)^2*sin(x)^{r(1, 3)}", lambda: f"atan({r(1, 5)}*x)",
        lambda: f"exp(x)*cos({r(1, 5)}*x)", lambda: f"abs({r(1, 4)}*x-{r(1, 6)})", lambda: f"1/({r(2, 5)}+cos(x))",
        lambda: "1/(1+exp(x))", lambda: f"x^{r(1, 4)}/sqrt(1+x^2)", lambda: f"abs(x^2-{r(1, 9)})",
        lambda: "exp(-x^2)", lambda: f"1/(x^4+{r(1, 5)})", lambda: f"abs(sin({r(1, 3)}*x))", lambda: "x*exp(x^3)",
    ])()
    a, b = sorted(R.sample(range(-3, 5), 2)) if "x^3)" not in f else (-1, 1)
    parts = [mpf(a) + mpf(b - a) * k / 48 for k in range(49)]
    # Corners are no problem for equal parts, but accurate only to these digits.
    add(f"integrate({f},x,{a},{b})", M.quad(lambda x: value(f, x=x), parts), digits=5 if "abs" in f else 9)
    if "abs" not in f and "exp(x^3)" not in f and "exp(-x^2)" not in f:
        xs = POINTS
        lines.append({"input": f"integrate({f},x)", "x": xs, "slopes": [plain(value(f, x=mpf(x))) for x in xs], "digits": 7})


def expression(depth):
    if depth == 0:
        return R.choice(["x", "x", "x^2", str(r(1, 9)), linear(), f"(x^2+{r(1, 9)})"])
    a, b = expression(depth - 1), expression(r(0, depth - 1))
    return R.choice([f"({a}+{b})", f"({a}-{b})", f"({a}*{b})", f"({a})/({b})", f"({a})^{r(2, 3)}", f"sin({a})",
                     f"cos({a})", f"exp({a})", f"ln({a})", f"sqrt({a})", f"abs({a})", f"tan({a})", f"atan({a})"])


def rewriting():
    e = expression(r(1, 3))

    def at(point, derivative=False):
        try:
            v = M.diff(lambda x: value(e, x=x), point) if derivative else value(e, x=mpf(point))
        except (ZeroDivisionError, ValueError):
            return None
        return float(M.re(v)) if abs(M.im(v)) < 1e-15 and 1e-6 < abs(v) < 1e6 else None

    for action in ("simplify", "expand", "factor", "diff"):
        # The derivative of what is complex in between may be, too.
        found = [(x, at(x, action == "diff")) for x in POINTS]
        found = [(x, v) for x, v in found if v is not None and at(x) is not None]
        if len(found) > 2 and "x" in e.replace("exp", ""):
            call = f"diff({e},x)" if action == "diff" else f"{action}({e})"
            lines.append({"input": call, "x": [x for x, _ in found], "values": [v for _, v in found], "digits": 6})


def equations():
    roots = sorted({S.Rational(r(-9, 9), r(1, 3)) for _ in range(r(1, 4))})
    f = "*".join(f"(x-({v}))" for v in roots)
    add(f"solve({f}=0,x)", *roots, unordered=True)
    add(f"solve({text(S.expand(S.prod(X - v for v in roots)))}=0,x)", *roots, unordered=True)
    a, b = r(2, 9), r(1, 9)
    add(f"solve({a}^x={b},x)", M.log(b) / M.log(a))
    add(f"solve(ln(x+{a})=2,x)", M.e**2 - a)
    root = (1 + M.sqrt(1 + 4 * b)) / 2
    add(f"solve(sqrt(x+{b})=x,x)", root)


for part, times in ((numbers, 8), (matrices, 8), (functions, 6), (limits_and_sums, 14), (integrals, 60), (rewriting, 45), (equations, 14)):
    for _ in range(times):
        part()
unique = {line["input"] + str(line.get("degrees")): line for line in lines}
path = Path(__file__).parent.parent / "crates/mathelier-core/tests/answers.jsonl"
path.write_text("".join(json.dumps(line) + "\n" for line in unique.values()))
print(f"{len(unique)} calculations")

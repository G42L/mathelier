#include "giac_bridge.h"

#include <cmath>
#include <cstdlib>
#include <cstring>
#include <ctime>
#include <initializer_list>
#include <ostream>
#include <stdexcept>
#include <streambuf>
#include <string>
#include <vector>

#include "giac.h"

#if defined(__ANDROID__) && defined(__aarch64__)
#include <malloc.h>

// On 64-bit ARM, Android 11 and later marks the top byte of heap addresses and
// ends processes that lose the mark. Giac keeps addresses in 48 bits, so it
// always does. This runs before Giac's own constructors. The manifest asks for
// the same; this also covers the tests, which have no manifest.
__attribute__((constructor(101))) static void turn_off_pointer_tags() {
  mallopt(M_BIONIC_SET_HEAP_TAGGING_LEVEL, M_HEAP_TAGGING_LEVEL_NONE);
}
#endif

namespace {

struct NullBuffer : std::streambuf {
  int overflow(int c) override { return c; }
};

std::ostream &silent() {
  static NullBuffer buffer;
  static std::ostream stream(&buffer);
  return stream;
}

char *copy(const std::string &s) {
  char *p = static_cast<char *>(std::malloc(s.size() + 1));
  if (p) std::memcpy(p, s.c_str(), s.size() + 1);
  return p;
}

gb_result fail(int status, const std::string &message) {
  gb_result r = {status, copy(message), nullptr};
  return r;
}

void start_clock(double limit) {
  giac::ctrl_c = giac::interrupted = giac::kbd_interrupted = false;
  giac::caseval_begin = std::time(nullptr);
  giac::caseval_maxtime = limit;
  giac::caseval_n = 0;
  giac::caseval_mod = 10;  // look at the clock every 10 checkpoints
}

// Degrees. Giac has a mode for them, but many of its integrals and other
// results are wrong there. So Giac always works in radians, and only what goes
// in and what comes out is converted.

bool one_of(const giac::unary_function_ptr &f, std::initializer_list<const giac::unary_function_ptr *> all) {
  for (const giac::unary_function_ptr *g : all)
    if (f == *g) return true;
  return false;
}

bool takes_angle(const giac::unary_function_ptr &f) {
  using namespace giac;
  return one_of(f, {at_sin, at_cos, at_tan, at_cot, at_sec, at_csc});
}

bool gives_angle(const giac::unary_function_ptr &f) {
  using namespace giac;
  return one_of(f, {at_asin, at_acos, at_atan, at_acot, at_asec, at_acsc, at_arg, at_angle});
}

// These mix angles with other numbers.
const char *const RADIANS_ONLY[] = {"polar_coordinates", "rectangular_coordinates", "polar_point", "rotation",
                                    "similarity", "plotpolar", "angle_radian", "polarplot", "atan2", nullptr};

giac::gen degree() { return giac::cst_pi / giac::gen(180); }

giac::gen product(const giac::gen &a, const giac::gen &b) {
  return giac::symbolic(giac::at_prod, giac::makesequence(a, b));
}

giac::gen convert(const giac::gen &g, bool in, const giac::context *ctx);

giac::gen convert_all(const giac::gen &g, bool in, const giac::context *ctx) {
  giac::vecteur v;
  for (const giac::gen &item : *g._VECTptr) v.push_back(convert(item, in, ctx));
  return giac::gen(v, g.subtype);
}

bool contains(const giac::gen &g, bool (*wanted)(const giac::unary_function_ptr &)) {
  if (g.type == giac::_VECT) {
    for (const giac::gen &item : *g._VECTptr)
      if (contains(item, wanted)) return true;
    return false;
  }
  if (g.type != giac::_SYMB) return false;
  return wanted(g._SYMBptr->sommet) || contains(g._SYMBptr->feuille, wanted);
}

bool about_angles(const giac::unary_function_ptr &f) { return takes_angle(f) || gives_angle(f); }

bool is_number(const giac::gen &g, const giac::context *ctx) {
  if (contains(g, about_angles)) return false;
  giac::gen d = giac::evalf_double(g, 1, ctx);
  return d.type == giac::_DOUBLE_ || d.type == giac::_CPLX;
}

// `g` times `number`, combined with the numbers that `g` contains as factors:
// 180*asin(1/3)/pi times pi/180 becomes asin(1/3).
giac::gen times(const giac::gen &g, giac::gen number, const giac::context *ctx) {
  giac::vecteur rest;
  std::vector<giac::gen> todo(1, g);
  while (!todo.empty()) {
    giac::gen f = todo.back();
    todo.pop_back();
    if (f.is_symb_of_sommet(giac::at_prod) && f._SYMBptr->feuille.type == giac::_VECT) {
      const giac::vecteur &factors = *f._SYMBptr->feuille._VECTptr;
      for (size_t i = factors.size(); i-- > 0;) todo.push_back(factors[i]);
    } else if (f.is_symb_of_sommet(giac::at_neg)) {
      number = -number;
      todo.push_back(f._SYMBptr->feuille);
    } else if (is_number(f, ctx)) {
      number = number * f;
    } else {
      rest.push_back(f);
    }
  }
  number = giac::normal(number, ctx);
  if (rest.empty()) return number;
  if (!giac::is_one(number)) rest.insert(rest.begin(), number);
  return rest.size() == 1 ? rest[0] : giac::symbolic(giac::at_prod, giac::gen(rest, giac::_SEQ__VECT));
}

// `in`: from what the user means to radians; otherwise back.
giac::gen convert(const giac::gen &g, bool in, const giac::context *ctx) {
  if (g.type == giac::_VECT) return convert_all(g, in, ctx);
  if (g.type != giac::_SYMB) return g;
  const giac::unary_function_ptr &f = g._SYMBptr->sommet;
  const giac::gen &arg = g._SYMBptr->feuille;
  if (in) {
    for (const char *const *name = RADIANS_ONLY; *name; ++name)
      if (std::strcmp(f.ptr()->s, *name) == 0)
        throw std::runtime_error(std::string(*name) + " works in radians only. Change the angle unit in the settings.");
  }
  giac::gen inner = convert(arg, in, ctx);
  if (takes_angle(f)) {
    if (!in) return giac::symbolic(f, giac::normal(inner / degree(), ctx));
    return giac::symbolic(f, contains(inner, gives_angle) ? times(inner, degree(), ctx) : product(inner, degree()));
  }
  giac::gen same = giac::symbolic(f, inner);
  if (!gives_angle(f)) return !in && f == giac::at_prod && contains(same, gives_angle) ? times(same, 1, ctx) : same;
  return product(in ? giac::inv(degree(), ctx) : degree(), same);
}

// Complex numbers. Giac shows them as it found them, such as (i*√3-1)/2.

giac::gen complex_form(const giac::gen &g, bool polar, bool exact, const giac::context *ctx) {
  using namespace giac;
  if (g.type == _VECT) {
    vecteur v;
    for (const gen &item : *g._VECTptr) v.push_back(complex_form(item, polar, exact, ctx));
    return gen(v, g.subtype);
  }
  if (g.is_symb_of_sommet(at_equal)) return symbolic(at_equal, complex_form(g._SYMBptr->feuille, polar, exact, ctx));
  if (!has_i(g)) return g;
  gen number = evalf_double(g, 1, ctx);
  if (number.type != _CPLX || !lidnt(number).empty()) return g;
  gen from = exact ? g : number;
  double a = evalf_double(re(number, ctx), 1, ctx)._DOUBLE_val, b = evalf_double(im(number, ctx), 1, ctx)._DOUBLE_val;
  if (a != a || b != b) return g;
  if (!exact) {
    // What rounding left behind.
    if (std::fabs(b) <= 1e-13 * std::fabs(a)) return a;
    if (std::fabs(a) <= 1e-13 * std::fabs(b)) from = number = gen(0.0, b);
  }
  auto tidy = [&](const gen &part) { return exact ? _simplify(part, ctx) : part; };
  auto same = [&](const gen &part, double value) {
    gen d = evalf_double(part, 1, ctx);
    return !has_i(part) && d.type == _DOUBLE_ && std::fabs(d._DOUBLE_val - value) <= 1e-9 * (1 + std::fabs(value));
  };
  // Longer than this, it explains nothing.
  auto readable = [&](const gen &part) { return part.print(ctx).size() <= g.print(ctx).size() + 24; };
  if (polar) {
    gen r = tidy(abs(from, ctx)), t = tidy(arg(from, ctx));
    if (!same(r, std::hypot(a, b)) || !same(t, std::atan2(b, a)) || !readable(r) || !readable(t)) return g;
    // atan(2)-pi has no sign to take out.
    bool back = std::atan2(b, a) < 0 && !t.is_symb_of_sommet(at_plus);
    gen angle = symbolic(at_prod, makesequence(back ? (exact ? tidy(-t) : -t) : t, cst_i));
    gen turn = symbolic(at_exp, back ? symbolic(at_neg, angle) : angle);
    return std::fabs(std::hypot(a, b) - 1) < 1e-13 ? turn : symbolic(at_prod, makesequence(r, turn));
  }
  gen x = exact ? tidy(re(from, ctx)) : gen(a), y = exact ? tidy(im(from, ctx)) : gen(b);
  if (!same(x, a) || !same(y, b) || !readable(x) || !readable(y)) return g;
  if (is_zero(y, ctx)) return x;
  bool minus = b < 0;
  gen size = minus ? (exact ? tidy(-y) : gen(-b)) : y;
  bool one = std::fabs(std::fabs(b) - 1) < 1e-13;
  gen part = one ? (minus ? -cst_i : cst_i) : symbolic(at_prod, makesequence(size, cst_i));
  if (minus && !one) part = symbolic(at_neg, part);
  return is_zero(x, ctx) ? part : symbolic(at_plus, makesequence(x, part));
}

}  // namespace

extern "C" gb_result gb_eval(const char *const *setup, int count,
                             const char *input, double limit) {
  // A new context for each request: no state survives from one to the next.
  giac::context fresh;
  giac::context *ctx = &fresh;
  giac::logptr(&silent(), ctx);
  giac::os_shell = false;  // no shell commands from expressions
  start_clock(limit);
  bool degrees = false, polar = false;
  try {
    for (int i = 0; i < count; ++i) {
      if (std::strcmp(setup[i], GB_DEGREES) == 0) {
        degrees = true;
        continue;
      }
      if (std::strcmp(setup[i], GB_POLAR) == 0) {
        polar = true;
        continue;
      }
      giac::gen definition(std::string(setup[i]), ctx);
      if (degrees) definition = convert(definition, true, ctx);
      giac::eval(definition, 1, ctx);
    }
    giac::first_error_line(0, ctx);
    giac::gen parsed(std::string(input), ctx);
    if (giac::first_error_line(ctx) > 0)
      return fail(GB_SYNTAX, "near '" + giac::error_token_name(ctx) + "'");

    if (degrees) parsed = convert(parsed, true, ctx);

    // Full depth, as in Xcas: a variable may hold an expression that uses
    // other variables.
    giac::gen value = giac::eval(parsed, giac::eval_level(ctx), ctx);
    if (giac::interrupted || giac::ctrl_c) return fail(GB_TIMEOUT, "");
    if (giac::is_undef(value)) return fail(GB_EVAL, "undefined result");

    giac::gen decimal;
    bool numeric = false;
    try {
      // pi and e are identifiers too, so look for variables after evalf.
      decimal = giac::evalf(value, 1, ctx);
      numeric = giac::lidnt(decimal).empty() && !giac::is_undef(decimal);
      bool compound = value.type == giac::_SYMB || value.type == giac::_VECT;
      // Giac answers sqrt(8)^2 with 4*2. Tidy up constants, unless the
      // question was how to factor them.
      if (numeric && compound && !std::strstr(input, "factor")) {
        giac::gen tidy = giac::_simplify(value, ctx);
        bool usable = !giac::interrupted && !giac::ctrl_c && !giac::is_undef(tidy);
        if (usable && tidy.print(ctx).size() <= value.print(ctx).size()) value = tidy;
      }
      // Factors stay as they are, but the numbers of a list are numbers.
      if (numeric && giac::has_i(decimal) && !giac::interrupted && !giac::ctrl_c) {
        giac::gen exact = complex_form(value, polar, true, ctx);
        if (!giac::interrupted && !giac::ctrl_c) value = exact;
        decimal = complex_form(decimal, polar, false, ctx);
      }
    } catch (...) {
      // The exact result is still valid.
    }
    giac::ctrl_c = giac::interrupted = false;

    if (degrees) {
      value = convert(value, false, ctx);
      if (!numeric) decimal = value;
    }
    std::string exact = value.print(ctx);
    gb_result r = {GB_OK, copy(exact), nullptr};
    if (numeric && value.type != giac::_INT_ && value.type != giac::_ZINT) {
      std::string approx = decimal.print(ctx);
      if (approx != exact) r.approx = copy(approx);
    }
    return r;
  } catch (std::exception &e) {
    bool stopped = giac::interrupted || giac::ctrl_c;
    giac::ctrl_c = giac::interrupted = false;
    return fail(stopped ? GB_TIMEOUT : GB_EVAL, e.what());
  } catch (...) {
    return fail(GB_EVAL, "unknown error");
  }
}

extern "C" void gb_free(gb_result r) {
  std::free(r.exact);
  std::free(r.approx);
}

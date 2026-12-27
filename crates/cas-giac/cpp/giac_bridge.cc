#include "giac_bridge.h"

#include <cstdlib>
#include <cstring>
#include <ctime>
#include <ostream>
#include <stdexcept>
#include <streambuf>
#include <string>

#include "giac.h"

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

}  // namespace

extern "C" gb_result gb_eval(const char *const *setup, int count,
                             const char *input, double limit) {
  // A new context for each request: no state survives from one to the next.
  giac::context fresh;
  giac::context *ctx = &fresh;
  giac::logptr(&silent(), ctx);
  giac::os_shell = false;  // no shell commands from expressions
  start_clock(limit);
  try {
    for (int i = 0; i < count; ++i)
      giac::eval(giac::gen(std::string(setup[i]), ctx), 1, ctx);
    giac::first_error_line(0, ctx);
    giac::gen parsed(std::string(input), ctx);
    if (giac::first_error_line(ctx) > 0)
      return fail(GB_SYNTAX, "near '" + giac::error_token_name(ctx) + "'");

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
        if (!giac::interrupted && !giac::ctrl_c && !giac::is_undef(tidy)) value = tidy;
      }
    } catch (...) {
      // The exact result is still valid.
    }
    giac::ctrl_c = giac::interrupted = false;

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

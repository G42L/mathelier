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

giac::context *session() {
  static NullBuffer buffer;
  static std::ostream silent(&buffer);
  static giac::context *ctx = nullptr;
  if (!ctx) {
    ctx = new giac::context;
    giac::logptr(&silent, ctx);
    giac::os_shell = false;  // no shell commands from expressions
  }
  return ctx;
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

extern "C" gb_result gb_eval(const char *input, double limit) {
  giac::context *ctx = session();
  start_clock(limit);
  try {
    giac::first_error_line(0, ctx);
    giac::gen parsed(std::string(input), ctx);
    if (giac::first_error_line(ctx) > 0)
      return fail(GB_SYNTAX, "near '" + giac::error_token_name(ctx) + "'");

    giac::gen value = giac::eval(parsed, 1, ctx);
    if (giac::interrupted || giac::ctrl_c) return fail(GB_TIMEOUT, "");
    if (giac::is_undef(value)) return fail(GB_EVAL, "undefined result");

    std::string exact = value.print(ctx);
    gb_result r = {GB_OK, copy(exact), nullptr};
    try {
      if (value.type != giac::_INT_ && value.type != giac::_ZINT) {
        giac::gen decimal = giac::evalf(value, 1, ctx);
        // pi and e are identifiers too, so look for variables after evalf.
        if (giac::lidnt(decimal).empty() && !giac::is_undef(decimal)) {
          std::string approx = decimal.print(ctx);
          if (approx != exact) r.approx = copy(approx);
        }
      }
    } catch (...) {
      // The exact result is still valid.
    }
    giac::ctrl_c = giac::interrupted = false;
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

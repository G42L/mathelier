// Minimal C interface to Giac: expression in, result out.
#pragma once
#ifdef __cplusplus
extern "C" {
#endif

enum gb_status { GB_OK = 0, GB_SYNTAX = 1, GB_EVAL = 2, GB_TIMEOUT = 3 };

typedef struct gb_result {
  int status;
  char *exact;   // result, or the error message when status != GB_OK
  char *approx;  // may be null
} gb_result;

// As the first of the setup lines: angles are in degrees.
#define GB_DEGREES "angle_radian:=0"
// As a line of the setup: complex numbers as r*e^(i*t) instead of a+b*i.
#define GB_POLAR "complex_form:=2"

// Not thread-safe: always call from the same thread.
gb_result gb_eval(const char *const *setup, int count, const char *input,
                  double limit_seconds);
void gb_free(gb_result r);

#ifdef __cplusplus
}
#endif

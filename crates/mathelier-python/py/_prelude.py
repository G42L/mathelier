"""Connects a script to the app. The Rust side calls the functions here."""

import builtins
import json
import sys

import _host
import _thread


class _Stream:
    encoding = "utf-8"
    errors = "strict"
    closed = False

    def __init__(self, kind):
        self.kind = kind

    def write(self, text):
        if not isinstance(text, str):
            raise TypeError(f"write() argument must be str, not {type(text).__name__}")
        _host.write(self.kind, text)
        return len(text)

    def writelines(self, lines):
        for line in lines:
            self.write(line)

    def flush(self):
        pass

    def isatty(self):
        return False

    def writable(self):
        return True


class _Input:
    encoding = "utf-8"

    def readline(self, size=-1):
        line = _host.input()
        return "" if line is None else line + "\n"

    def read(self, size=-1):
        return "".join(self)

    def __iter__(self):
        return iter(self.readline, "")

    def isatty(self):
        return False


def _input(prompt="", /):
    print(prompt, end="")
    line = _host.input()
    if line is None:
        raise EOFError
    return line


def _open(*args, **kwargs):
    raise OSError("scripts have no access to files")


def _no_threads(*args, **kwargs):
    raise RuntimeError("scripts can't start threads")


for _name in ("start_new_thread", "start_new", "start_joinable_thread"):
    if hasattr(_thread, _name):
        setattr(_thread, _name, _no_threads)

sys.stdout = sys.__stdout__ = _Stream("text")
sys.stderr = sys.__stderr__ = _Stream("error")
sys.stdin = sys.__stdin__ = _Input()
sys.set_int_max_str_digits(0)
builtins.input = _input
builtins.open = _open

_scripts = {}


class _Loader:
    def __init__(self, source):
        self.source = source

    def create_module(self, spec):
        return None

    def exec_module(self, module):
        name = module.__name__
        exec(compile(self.source, name, "exec"), module.__dict__)


class _Finder:
    """Lets scripts import each other."""

    @staticmethod
    def find_spec(name, path=None, target=None):
        if path is None and name in _scripts:
            from importlib.machinery import ModuleSpec

            return ModuleSpec(name, _Loader(_scripts[name]))
        return None


sys.meta_path.append(_Finder)


def setup(scripts):
    _scripts.update(json.loads(scripts))


def finish():
    mathelier = sys.modules.get("mathelier")
    if mathelier is not None and hasattr(mathelier, "show"):
        mathelier.show()


def _where(frame_file, line, function, main):
    text = f"line {line}" if frame_file == main else f"{frame_file}, line {line}"
    return text if function.startswith("<") else f"{text}, in {function}"


def _describe(e, main, depth=0):
    """Short enough for a phone: what went wrong, then where."""
    cause = e.__cause__ or (None if e.__suppress_context__ else e.__context__)
    if cause is not None and depth < 5:
        _describe(cause, main, depth + 1)
        print("Then, while that was handled:", file=sys.stderr)
    own = {main, "console", *_scripts}
    places = []
    line = None
    if isinstance(e, SyntaxError):
        file = e.filename if e.filename in own else main
        if e.lineno is not None:
            places.append(_where(file, e.lineno, "<module>", main))
            if file == main:
                line = e.lineno
        text = e.msg
    else:
        try:
            text = str(e)
        except Exception:
            text = ""
    trace = e.__traceback__
    while trace is not None:
        code = trace.tb_frame.f_code
        if code.co_filename in own and code.co_filename != "console":
            places.append(_where(code.co_filename, trace.tb_lineno, code.co_name, main))
            if code.co_filename == main:
                line = trace.tb_lineno
        trace = trace.tb_next
    name = type(e).__name__
    print(f"{name}: {text}" if text else name, file=sys.stderr)
    places.reverse()
    if len(places) > 8:
        places = places[:4] + [f"… {len(places) - 8} more …"] + places[-4:]
    for place in places:
        print("  " + place, file=sys.stderr)
    return line


def failed(e, main):
    if isinstance(e, SystemExit):
        if e.code not in (None, 0):
            print(e.code, file=sys.stderr)
        return
    line = _describe(e, main)
    if line is not None:
        _host.event(json.dumps({"type": "line", "line": line}))

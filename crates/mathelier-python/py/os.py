"""What the standard library needs from os. Scripts have no system access."""

import abc
import posixpath as path
import sys
import time

name = "posix"
sep = "/"
altsep = None
curdir = "."
pardir = ".."
extsep = "."
pathsep = ":"
linesep = "\n"
devnull = "/dev/null"
environ = {}
error = OSError


class PathLike(abc.ABC):
    @abc.abstractmethod
    def __fspath__(self):
        raise NotImplementedError


def fspath(path):
    if isinstance(path, (str, bytes)):
        return path
    return type(path).__fspath__(path)


def fsencode(name):
    return fspath(name).encode()


def fsdecode(name):
    name = fspath(name)
    return name.decode() if isinstance(name, bytes) else name


def getenv(key, default=None):
    return default


def getcwd():
    return "/"


def getpid():
    return 1


def urandom(size):
    from _random import Random

    return Random().getrandbits(8 * size).to_bytes(size, "little") if size else b""


def __getattr__(name):
    if name.startswith("__"):
        raise AttributeError(name)
    raise AttributeError(f"os.{name} isn't available: scripts have no access to files or the system")


sys.modules["os.path"] = path

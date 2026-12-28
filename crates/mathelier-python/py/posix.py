"""importlib needs this module to exist. Scripts have no system access."""


def __getattr__(name):
    raise AttributeError(f"{name} isn't available: scripts have no access to files or the system")

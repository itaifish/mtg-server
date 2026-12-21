"""The error every bounded wait raises. `run.py` stops the fleet when it sees one."""


class WaitTimeoutError(RuntimeError):
    pass

"""`U`, dollars per million self-play games. From `bots/ops`: `uv run u.py --help`."""

import sys

from mtg_ops.u_cli import main

if __name__ == "__main__":
    sys.exit(main())

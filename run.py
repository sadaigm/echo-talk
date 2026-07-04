#!/usr/bin/env python3
"""Top-level launcher.

Two uses:
  - Run from source:        python run.py            (equivalent to: python -m echotalk)
  - PyInstaller entrypoint: this file is what the spec freezes. Importing `echotalk` as a
    package keeps the relative imports inside the package working in the frozen binary.
"""
import sys

from echotalk.__main__ import main

if __name__ == "__main__":
    sys.exit(main())

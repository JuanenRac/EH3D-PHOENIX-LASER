#!/usr/bin/env python3
# =============================================================================
# EH3D-PHOENIX-LASER - tools/test_headers.py
# Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
# GPL-3.0-or-later - see LICENSE
# =============================================================================
"""A header of authorship that names another repository or another file is found: `python -m unittest discover -s tools`."""

import unittest

import headers

REPO = "EH3D-EXAMPLE"


class MisnamedTest(unittest.TestCase):
    def test_the_header_of_the_file_itself_passes(self):
        text = headers.header(REPO, "src/lib.rs", "//") + "fn f() {}\n"
        self.assertFalse(headers.misnamed(text, REPO, "src/lib.rs", "//"))

    def test_the_header_of_another_repository_is_found(self):
        text = headers.header("EH3D-OTHER", "src/lib.rs", "//")
        self.assertTrue(headers.misnamed(text, REPO, "src/lib.rs", "//"))

    def test_the_header_of_another_file_is_found(self):
        text = headers.header(REPO, "src/other.rs", "//")
        self.assertTrue(headers.misnamed(text, REPO, "src/lib.rs", "//"))


if __name__ == "__main__":
    unittest.main()

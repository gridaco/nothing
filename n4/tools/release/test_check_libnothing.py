"""Check Nothing release tags and historical N4 inputs against Python versions."""

from unittest import TestCase

from check_libnothing import expected_version


class VersionTests(TestCase):
    def test_n4_tags_and_pep440_prereleases(self):
        for tag, version in {
            "n4-v0.9.8": "0.9.8",
            "v0.9.9": "0.9.9",
            "v0.9.9-rc.1": "0.9.9rc1",
            "n4-v0.1.0-alpha.4": "0.1.0a4",
            "n4-v0.10.0-beta.2": "0.10.0b2",
            "n4-v1.10.12-rc.0": "1.10.12rc0",
        }.items():
            with self.subTest(tag=tag):
                self.assertEqual(expected_version(tag), version)

    def test_private_build_precedes_the_next_tag(self):
        self.assertEqual(expected_version("n4-v0.9.8", development="1"), "0.9.9.dev1")
        self.assertEqual(expected_version("v0.9.9", development="10"), "0.9.10.dev10")
        with self.assertRaises(ValueError):
            expected_version("n4-v0.9.9-rc.1", development="2")
        for development in ("", "01", "-2", "1+local"):
            with self.subTest(development=development), self.assertRaises(ValueError):
                expected_version("n4-v0.9.8", development=development)

    def test_no_ambiguous_versions(self):
        for tag in (
            "0.9.8", "v0.9", "v00.9.8", "v0.9.08", "v0.9.8\n", "n4-v0.9",
            "n4-v0.9.8+build", "n4-v0.9.8-rc", "n4-v0.9.8-alpha.01",
            "n4-v0.9.8-preview.1", "n4-v0.9.8-b.1", "n4-v0.9.8-rc.1.extra",
        ):
            with self.subTest(tag=tag), self.assertRaises(ValueError):
                expected_version(tag)

"""Check Nothing release tags, private builds and local candidate staging."""

from io import BytesIO
from pathlib import Path
import tarfile
from tempfile import TemporaryDirectory
import tomllib
from unittest import TestCase

from check_libnothing import PRIVATE, SDK, candidate, candidate_manifest, expected_version, verify_pax_headers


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


class CandidateTests(TestCase):
    def setUp(self):
        self.manifest = (SDK / "pyproject.toml").read_text(encoding="utf-8")

    def test_only_version_and_private_classifier_change(self):
        for release, pep440 in {
            "1.2.3": "1.2.3", "1.2.3-alpha.0": "1.2.3a0",
            "0.10.11-beta.23": "0.10.11b23", "1.2.3-rc.4": "1.2.3rc4",
        }.items():
            with self.subTest(release=release):
                expected = tomllib.loads(self.manifest)
                expected["project"]["version"] = pep440
                expected["project"]["classifiers"].remove(PRIVATE)
                self.assertEqual(tomllib.loads(candidate_manifest(self.manifest, release)), expected)

    def test_requires_bare_canonical_release_input(self):
        for release in (
            "v1.2.3", "n4-v1.2.3", "01.2.3", "1.02.3", "1.2.03", "1.2.3-alpha.00",
            "1.2.3rc1", "1.2.3-rc", "1.2.3-preview.1", "1.2.3+build", "1.2.3\n",
        ):
            with self.subTest(release=release), self.assertRaises(ValueError):
                candidate_manifest(self.manifest, release)

    def test_requires_a_private_development_checkout(self):
        for text in (
            self.manifest.replace(PRIVATE, "public"),
            self.manifest.replace(".dev", ".post"),
            self.manifest + f'    "{PRIVATE}",\n',
        ):
            with self.assertRaisesRegex(ValueError, "private development"):
                candidate_manifest(text, "1.2.3")

    def test_does_not_write_inside_checkout_or_replace_an_existing_candidate(self):
        with TemporaryDirectory() as folder:
            target = Path(folder)
            prior = target / "prior.whl"
            prior.write_bytes(b"keep")
            for path in (SDK / "candidate", target):
                with self.subTest(path=path), self.assertRaisesRegex(ValueError, "outside the checkout"):
                    candidate(path, "1.2.3")
            self.assertEqual(prior.read_bytes(), b"keep")


class SourceArchiveTests(TestCase):
    content = b"Name: libnothing\nVersion: 0.9.11\n"

    def archive(self, file_format, *, extension_format=None):
        buffer = BytesIO()
        member = tarfile.TarInfo("libnothing-0.9.11/PKG-INFO")
        member.size = len(self.content)
        with tarfile.open(fileobj=buffer, mode="w:gz", format=file_format) as archive:
            if extension_format is not None:
                metadata = b"14 mtime=1.25\n"
                extension = tarfile.TarInfo("PaxHeader")
                extension.type = tarfile.XHDTYPE
                extension.size = len(metadata)
                archive.format = extension_format
                archive.addfile(extension, BytesIO(metadata))
                archive.format = file_format
            archive.addfile(member, BytesIO(self.content))
        buffer.seek(0)
        return tarfile.open(fileobj=buffer, mode="r:gz")

    def test_reads_pax_extension_and_payload(self):
        with self.archive(tarfile.PAX_FORMAT, extension_format=tarfile.PAX_FORMAT) as archive:
            verify_pax_headers(archive)
            member, = archive.getmembers()
            self.assertEqual(member.pax_headers["mtime"], "1.25")
            self.assertEqual(archive.extractfile(member).read(), self.content)

    def test_rejects_gnu_even_for_an_ordinary_short_name(self):
        with self.archive(tarfile.GNU_FORMAT) as archive:
            with self.assertRaisesRegex(ValueError, "POSIX pax headers"):
                verify_pax_headers(archive)

    def test_rejects_mixed_headers(self):
        for file_format, extension_format in (
            (tarfile.PAX_FORMAT, tarfile.GNU_FORMAT),
            (tarfile.GNU_FORMAT, tarfile.PAX_FORMAT),
        ):
            with (
                self.subTest(file_format=file_format),
                self.archive(file_format, extension_format=extension_format) as archive,
            ):
                member, = archive.getmembers()
                self.assertEqual(member.pax_headers["mtime"], "1.25")
                with self.assertRaisesRegex(ValueError, "POSIX pax headers"):
                    verify_pax_headers(archive)

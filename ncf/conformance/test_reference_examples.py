"""Exercise the published reference verifier's failure paths."""

import argparse
import json
from pathlib import Path
import shutil
from tempfile import TemporaryDirectory
from unittest.mock import patch

import reference_examples as verifier


def expect_failure(check, expected):
    try:
        check()
    except ValueError as error:
        if expected not in str(error):
            raise
    else:
        raise AssertionError(f"expected failure containing {expected!r}")


def check_failures(preview):
    examples = json.loads((verifier.HERE / "reference-examples.json").read_text())
    example = next(example for example in examples if example["id"] == "centered-rectangle")
    fixture = verifier.ROOT / example["source"]
    images = verifier.MEDIA / example["id"]
    with TemporaryDirectory(prefix="ncf-reference-test-") as temporary:
        root = Path(temporary)
        source = root / example["source"]
        source.parent.mkdir(parents=True)
        original = fixture.read_bytes()
        source.write_bytes(original)
        media = root / "media"
        shutil.copytree(images, media / example["id"])

        with patch.multiple(verifier, ROOT=root, MEDIA=media):
            def check(write=False):
                verifier.process_example(example, preview, root, write)

            def check_root():
                verifier.check_media_root([example], write=False)

            check_root()
            stray_file = media / "stray.txt"
            stray_file.touch()
            expect_failure(check_root, "published examples differ from the manifest")
            stray_file.unlink()
            stray_directory = media / "undeclared"
            stray_directory.mkdir()
            expect_failure(check_root, "published examples differ from the manifest")
            stray_directory.rmdir()

            check()

            output = media / example["id"]
            shutil.copyfile(output / "0.webp", output / "4.webp")
            expect_failure(check, "4.webp: pixel")
            shutil.copyfile(images / "4.webp", output / "4.webp")

            download = output / "source.nothing"
            download.write_bytes(original + b"<!-- stale download -->\n")
            expect_failure(check, "source.nothing: stale source bytes")
            download.write_bytes(original)

            (output / "9.webp").touch()
            expect_failure(check, "published files differ from the manifest")
            (output / "9.webp").unlink()

            (output / "undeclared").mkdir()
            expect_failure(check, "published files differ from the manifest")
            (output / "undeclared").rmdir()

            nested = output / "scenes" / "child.nothing"
            nested.parent.mkdir()
            nested.touch()
            expected = {path.relative_to(output) for path in output.rglob("*") if path.is_file()}
            verifier.check_example_directory(output, expected, write=False)
            nested.unlink()
            nested.symlink_to(download)
            expect_failure(lambda: verifier.check_example_directory(output, expected, write=False),
                           "unexpected symbolic link")
            nested.unlink()
            nested.parent.rmdir()

            source.write_bytes(original + b"<!-- same pixels -->\n")
            expect_failure(check, "stale source, resource or metadata")

            # An incorrect frame 0 must fail before regeneration can invoke the encoder.
            source.write_bytes(original.replace(b'<rect width="12"', b'<rect anchor-u="0" width="12"'))
            expect_failure(lambda: check(write=True), "frame 0: pixel")
            source.write_bytes(original.replace(b'frame="0" value="0"', b'frame="0" value="90"'))
            expect_failure(lambda: check(write=True), "frame 0: pixel")
            assert (output / "example.json").read_bytes() == (images / "example.json").read_bytes()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("preview", type=Path, help="path to the built ncf-preview CLI")
    check_failures(parser.parse_args().preview.resolve())

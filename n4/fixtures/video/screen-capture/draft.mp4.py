"""Create the half-size draft with the recorded browser capture's exact timeline."""
from pathlib import Path
import tempfile

from make_proxy import make


if __name__ == '__main__':
    root = Path(__file__).resolve().parent
    target = root / 'draft.generated.mp4'
    with tempfile.TemporaryDirectory(dir=root) as temp:
        output = Path(temp) / target.name
        make(root / 'recording.mp4', output, shift=False)
        output.replace(target)

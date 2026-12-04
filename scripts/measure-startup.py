"""Windows process-to-input-idle comparison and the native first-image checkpoint.

Only processes created by this script are terminated. Use disposable test images.
WaitForInputIdle measures queue readiness, not proof of an image on the monitor.
"""
import argparse
import ctypes
from ctypes import wintypes
import json
import os
from pathlib import Path
import statistics
import subprocess
import tempfile
import time

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--original', type=Path, required=True)
parser.add_argument('--current', type=Path, required=True)
parser.add_argument('--previous', type=Path)
parser.add_argument('--image', type=Path, required=True)
parser.add_argument('--output', type=Path, required=True)
parser.add_argument('--samples', type=int, default=7)
args = parser.parse_args()
if os.name != 'nt' or args.samples < 3:
    parser.error('Windows and at least three samples are required')
programs = {'qt-original': args.original, 'rust-native': args.current}
if args.previous:
    programs['rust-previous'] = args.previous
for path in [args.image, *programs.values()]:
    if not path.is_file():
        parser.error(f'Missing file: {path}')
wait = ctypes.WinDLL('user32').WaitForInputIdle
wait.argtypes = [wintypes.HANDLE, wintypes.DWORD]
wait.restype = wintypes.DWORD
rows = []
for index in range(args.samples):
    for label, executable in programs.items():
        started = time.perf_counter()
        process = subprocess.Popen([str(executable.resolve()), str(args.image.resolve())], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            result = wait(wintypes.HANDLE(int(process._handle)), 10000)
            elapsed = (time.perf_counter() - started) * 1000
            if result:
                raise RuntimeError(f'{label}: WaitForInputIdle failed ({result})')
            rows.append({'program': label, 'run': index, 'input_idle_ms': elapsed})
        finally:
            if process.poll() is None:
                process.terminate()
            process.wait(timeout=10)
first_images = []
with tempfile.TemporaryDirectory(prefix='qview-startup-') as temporary:
    for index in range(args.samples):
        path = Path(temporary) / f'{index}.json'
        environment = os.environ.copy()
        environment['QVIEW_NATIVE_STARTUP_REPORT'] = str(path)
        process = subprocess.run([str(args.current.resolve()), str(args.image.resolve())], env=environment, timeout=30, capture_output=True)
        if process.returncode or not path.is_file():
            raise RuntimeError('Native first-image checkpoint failed')
        first_images.append(json.loads(path.read_text()))
summary = {label: statistics.median(row['input_idle_ms'] for row in rows if row['program'] == label) for label in programs}
summary['native_first_image_checkpoint_ms'] = statistics.median(row['first_image_present_ms'] for row in first_images)
output = {'metric': 'process-to-input-idle; native paint + GdiFlush + DwmFlush checkpoint separately', 'samples_per_program': args.samples, 'summary_ms': summary, 'input_idle_samples': rows, 'native_first_image_samples': first_images}
args.output.parent.mkdir(parents=True, exist_ok=True)
args.output.write_text(json.dumps(output, indent=2) + '\n', encoding='utf-8')
print(json.dumps(summary, indent=2))

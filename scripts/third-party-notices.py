"""Generate distribution notices from Cargo metadata without copying build paths."""
import json
from pathlib import Path
import sys

metadata = json.loads(sys.stdin.read())
output = Path(sys.argv[1])
sections = ["qView++ third-party dependency notices\n\nThis inventory includes Cargo dependencies for supported targets.\n"]
for package in sorted(metadata['packages'], key=lambda p: (p['name'], p['version'])):
    if package.get('source') is None:
        continue
    sections.append(f"\n{'=' * 72}\n{package['name']} {package['version']}\nLicense: {package.get('license') or 'See license files below'}\nRepository: {package.get('repository') or 'Not specified'}\n")
    directory = Path(package['manifest_path']).parent
    candidates = set()
    for pattern in ('LICENSE*', 'LICENCE*', 'COPYING*', 'NOTICE*', '*license*.txt', '*License*.txt'):
        candidates.update(path for path in directory.rglob(pattern) if path.is_file())
    if package.get('license_file'):
        candidates.add(directory / package['license_file'])
    for path in sorted(candidates):
        sections.append(f"\n--- {path.relative_to(directory).as_posix()} ---\n")
        sections.append(path.read_text(encoding='utf-8', errors='replace'))
        sections.append('\n')
output.parent.mkdir(parents=True, exist_ok=True)
output.write_text(''.join(sections), encoding='utf-8')
print(f"Generated {output.name}: {len(sections)} notice sections")

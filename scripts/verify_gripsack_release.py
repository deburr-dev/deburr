#!/usr/bin/env python3
"""Verify that Gripsack 1.0 selects the exact qualified deburr archive and runs it.

Operator-only, after publication. The lock step may download from GitHub. Never
apply a generation, pass GitHub tokens, or use the operator's Gripsack home or lock.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import tempfile
import tomllib


def require(condition, message):
    if not condition:
        raise ValueError(message)


def verify_plans(project, saved, run):
    """Use actual producer frames. No synthetic plan or installed home file can satisfy this check."""
    default = 'home/.config/helix/config.toml'
    override = 'home.work/.config/helix/config.toml'
    mapped = 'inputs/history-settings'
    fragment = 'home/.config/helix/languages.toml'
    files = {default: b'[editor]\nscrolloff = 5\n',
             override: '# π\n[editor]\nscrollof = 5\n'.encode(),
             mapped: b'search_mode = "prefix"\n',
             fragment: b'[[incomplete TOML fragment\n'}
    for path, content in files.items():
        (project/path).parent.mkdir(exist_ok=True, parents=True)
        (project/path).write_bytes(content)
    run(0, 'init', '--home')
    run(0, '--home', 'lock', '--check')
    for environment, selected, status in [('default', default, 0), ('work', override, 1)]:
        saved.write_text(run(0, 'plan', environment, '--json', '--locked').stdout)
        report = json.loads(run(status, 'run', '--', 'deburr', 'check', '--layout',
                                'gripsack='+environment, '--gripsack-plan', str(saved),
                                '--format', 'json', '.').stdout)
        require({(f['tool'], f['path']) for f in report['files']} == {('helix', selected), ('atuin', mapped)},
                'layout selected the wrong source or definition')
        require(all(f['version_source'] == 'unknown' for f in report['files']), 'inferred a tool version')
        require(any(s['destination'] == '~/.config/helix/languages.toml' for s in report['layout_skips']),
                'block not identified as a skipped fragment')
        if status:
            finding, = report['diagnostics']
            require(finding['file'] == override and finding['code'] == 'DBR-K001'
                    and files[override][finding['start']:finding['end']] == b'scrollof'
                    and finding['fix'] is None, 'layered check did not locate the workspace typo read-only')
        else:
            require(not report['diagnostics'], 'hidden work layer affected default environment')
    require(all((project/p).read_bytes() == b for p, b in files.items()), 'plan check changed a source')


def verify(grip, archive):
    name = archive.name
    match = re.fullmatch(r'deburr-([0-9]+\.[0-9]+\.[0-9]+)-x86_64-unknown-linux-musl\.tar\.gz', name)
    require(match, 'expected the qualified Linux x86_64 musl .tar.gz')
    version = match[1]
    with archive.open('rb') as stream:
        digest = hashlib.file_digest(stream, 'sha256').hexdigest()
    with tempfile.TemporaryDirectory(prefix='deburr-consumer-') as tmp:
        root = Path(tmp)
        home = root / 'home'
        project = root / 'project'
        project.mkdir(); home.mkdir()
        env = {k: os.environ[k] for k in ('HTTPS_PROXY', 'NO_PROXY', 'SSL_CERT_FILE') if k in os.environ}
        env.update(HOME=str(home), GRIPSACK_HOME=str(root/'state'), PATH=os.defpath,
                   CI='true', NO_COLOR='1', LC_ALL='C')

        def run(status, *args):
            result = subprocess.run([grip, *args], cwd=project, env=env, stdin=subprocess.DEVNULL,
                                    capture_output=True, text=True, timeout=120)
            require(result.returncode == status, f'grip {args}: expected {status}, got {result.returncode}: {result.stderr}')
            return result

        (project/'gripsack.toml').write_text(
            f'[tools]\ndeburr = "github:deburr-dev/deburr@v{version}"\n'
            '[files]\n"~/.config/helix/languages.toml" = "block"\n'
            '"~/.config/atuin/config.toml" = { copy = "inputs/history-settings" }\n[environments.work]\n')
        file = Path('mirror/.config/helix/config.toml')
        source = project / file
        source.parent.mkdir(parents=True)
        args = ('run', '--', 'deburr', 'check', '--layout', 'home=mirror', '--no-probe', '--format', 'json')
        try:
            run(0, 'lock')
            lock = project/'gripsack.lock'
            initial = lock.read_bytes()
            doc = tomllib.loads(initial.decode())
            require(doc['version'] == 1, 'expected lock format 1')
            tool, = doc['tool']
            require((tool['name'], tool['version']) == ('deburr', 'v'+version), 'wrong provider or release tag')
            platform = tool['linux-x86_64']
            require(platform['url'] == f'https://github.com/deburr-dev/deburr/releases/download/v{version}/{name}', 'wrong release asset')
            require(platform['sha256'] == digest, 'download is not the locally qualified archive')
            require(platform['strip'] == 1 and platform['bin'] == {'deburr': 'deburr'} and 'glibc' not in platform,
                    'Gripsack did not infer the single static command')
            run(0, 'lock', '--check')
            require(run(0, 'run', '--', 'deburr', '--version').stdout.splitlines()[0] == 'deburr '+version,
                    'launched binary has the wrong version')
            source.write_text('[editor]\nscrolloff = 5\n')
            clean = json.loads(run(0, *args, str(file)).stdout)
            require(clean['schema'] == 'deburr.diagnostics/v1' and clean['summary']['files_checked'] == 1
                    and not clean['diagnostics'] and clean['skipped'] == 0, 'valid config was not checked cleanly')
            typo = b'[editor]\nscrollof = 5\n'
            source.write_bytes(typo)
            report = json.loads(run(1, *args, str(file)).stdout)
            finding, = report['diagnostics']
            require(finding['code'] == 'DBR-K001' and finding['file'] == str(file)
                    and typo[finding['start']:finding['end']] == b'scrollof', 'wrong typo or source span')
            incomplete = run(2, *args, 'missing.toml')
            require(not incomplete.stdout and incomplete.stderr, 'incomplete check emitted a successful frame')
            verify_plans(project, root/'plan.json', run)
            require(lock.read_bytes() == initial and source.read_bytes() == typo, 'checking changed an input')
        finally:
            # Gripsack seals its store directories. Unseal only directories in this
            # disposable sandbox, without following links into other locations.
            for directory, _, _ in os.walk(root, followlinks=False):
                os.chmod(directory, os.stat(directory).st_mode | stat.S_IWUSR | stat.S_IXUSR)
    print(f'Gripsack verified {name}: SHA-256 {digest}; one static command; exits 0/1/2; default/work plan v1 layouts')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('archive', type=Path)
    parser.add_argument('--grip', default='grip', help='Gripsack 1.0 executable (default: grip on PATH)')
    args = parser.parse_args()
    grip = shutil.which(args.grip)
    if grip is None:
        parser.error('Gripsack executable not found')
    try:
        verify(str(Path(grip).absolute()), args.archive)
    except (OSError, ValueError, KeyError, IndexError, subprocess.TimeoutExpired) as exc:
        parser.exit(1, f'consumer check failed: {exc}\n')


if __name__ == '__main__':
    main()

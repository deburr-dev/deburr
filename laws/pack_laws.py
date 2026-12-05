"""Run L1/L2/L3/L4/L6/L8 against the actual binary: python3 laws/pack_laws.py BIN."""

import argparse
from dataclasses import dataclass
import json
import os
from pathlib import Path
import random
import subprocess
import tempfile
import tomllib


PACKS = Path(__file__).resolve().parents[1] / 'packs'
HOME = Path('home')
RANK = {'info': 0, 'warning': 1, 'error': 2}


def quote(s):
    return json.dumps(s, ensure_ascii=False).replace('\x7f', '\\u007f')


def literal(v):
    if isinstance(v, str):
        return quote(v)
    if isinstance(v, list):
        return '[' + ', '.join(map(literal, v)) + ']'
    if isinstance(v, dict):
        return '{' + ', '.join(f'{quote(k)} = {literal(x)}' for k, x in v.items()) + '}'
    return json.dumps(v)


def document(fields):
    return ('# é 🦋\r\n' + ''.join(f'{quote(k)} = {literal(v)}\r\n' for k, v in fields.items())).encode()


def schema(raw):
    if not isinstance(raw, str):
        return raw
    if raw.startswith('['):
        return {'item': raw[1:-1]}
    return {'type': raw}


def fresh(fields, name):
    while name in fields:
        name += '!'
    return name


def children(node):
    fields = node.get('key', {})
    yield from fields.items()
    if 'each' in node or node.get('open'):
        # A dotted, non-ASCII map key is ONE segment and must not shadow an exact key.
        yield fresh(fields, 'dynamic.🦋'), node.get('each', 'free')


def free_examples(raw):
    """Pack independent witnesses into one table/array; keep incompatible union shapes separate."""
    node = schema(raw)
    if node.get('type') == 'free':
        return 1, [False, [{'array.項': [1, '🦋']}, {}], {'inner.🦋': [{'unknown': False}]}]
    if 'any' in node:
        cases = [free_examples(alt) for alt in node['any']]
        return sum(n for n, _ in cases), [v for _, vs in cases for v in vs]
    if 'item' in node:
        n, items = free_examples(node['item'])
        return n, [items] if items else []
    count, columns = 0, {}
    for k, child in children(node):
        n, vs = free_examples(child)
        count += n
        if vs:
            columns[k] = vs
    return count, [{k: vs[i] for k, vs in columns.items() if i < len(vs)}
                   for i in range(max(map(len, columns.values()), default=0))]


@dataclass
class Fault:
    fields: dict
    code: str
    token: bytes
    array_item: bool


def fault_cases(raw, path=()):
    """Independent witnesses, not a schema evaluator. Don't posit a fault inside a union."""
    node = schema(raw)
    if {'since', 'deprecated', 'removed'} & node.keys() or node.get('type') == 'free':
        return

    def fault(value, code, token, sibling=None):
        for part in reversed(path):
            if part is None:  # array item
                value = [value] if sibling is None else [sibling, value]
            else:
                value = {part: value}
            sibling = None
        return Fault(value, code, literal(token).encode(), path[-1:] == (None,))

    if 'any' in node:
        # Only assert a union failure when the outer kind itself is impossible, never
        # infer rejection from a single branch. An array is not any of these scalar kinds.
        scalar = {'bool', 'int', 'float', 'string', 'datetime', 'null'}
        if all('enum' in alt or alt.get('type') in scalar for alt in map(schema, node['any'])):
            bad = ['not a scalar 🦋']
            yield fault(bad, 'DBR-T001', bad)
    elif 'item' in node:
        bad = 'not an array 🦋'
        yield fault(bad, 'DBR-T001', bad)
        yield from fault_cases(node['item'], (*path, None))
    elif 'enum' in node or node.get('type', 'table') != 'table':
        if 'enum' in node:
            good = node['enum'][0]
        else:
            kind = node['type']
            good = {'bool': True, 'int': node.get('min', node.get('max', 1)),
                    'float': 1.5, 'string': '合法🦋'}.get(kind)
        bad = -983145672 if isinstance(good, str) else 'not valid 🦋'
        yield fault(bad, 'DBR-T001', bad, good)
    else:
        if 'each' not in node and not node.get('open'):
            key = fresh(node.get('key', {}), 'misspelled.🦋')
            yield fault({key: 1}, 'DBR-K001', key)
        for key, child in children(node):
            yield from fault_cases(child, (*path, key))


def matching_path(pattern):
    root, *rest = pattern.replace('*', 'law-sample').split('/')
    if root == '{home}':
        return HOME.joinpath(*rest)
    if root == '{config}':
        return HOME.joinpath('.config', *rest)
    return Path(root, *rest)


class Runner:
    def __init__(self, binary):
        self.binary = binary
        self.env = {'HOME': str(HOME.resolve()), 'CI': 'true', 'NO_COLOR': '1', 'PATH': ''}

    def run(self, args, data=b''):
        return subprocess.run([self.binary, *args], env=self.env, input=data, capture_output=True, timeout=30)

    def check(self, paths, versions):
        flags = [v for tool, version in versions.items() if version is not None
                 for v in ('--tool-version', f'{tool}={version}')]
        return self.run(['check', '--layout', f'home={HOME}', '--no-probe', '--format', 'json',
                         *flags, '--', *paths])


def position(data, offset):
    prefix = data[:offset].decode('utf-8')
    return (1 + prefix.count('\n'), 1 + len(prefix.rsplit('\n', 1)[-1]))


def fixture_path(reported):
    return Path(reported).resolve().relative_to(Path.cwd())


def frame(proc, files, skipped=0):
    assert proc.returncode in (0, 1), (proc.args, proc.returncode, proc.stderr)
    report = json.loads(proc.stdout)
    assert report['schema'] == 'deburr.diagnostics/v1' and report['skipped'] == skipped, report
    packs = report['packs']
    assert [p['id'] for p in packs] == sorted(set(files.values())), packs
    assert all(p['source'] == 'embedded' for p in packs), packs
    checked = report['files']
    assert [(fixture_path(f['path']), f['tool']) for f in checked] == sorted(files.items(), key=lambda p: str(p[0])), checked
    summary = report['summary']
    assert summary['files_checked'] == len(files), summary
    diags = report['diagnostics']
    for sev in RANK:
        assert summary[sev + 's'] == sum(d['severity'] == sev for d in diags), report
    assert proc.returncode == int(summary['errors'] != 0), report
    standings = {f['path']: f['standing'] for f in checked}
    for d in diags:
        assert d['standing'] == standings[d['file']], d
        data = Path(d['file']).read_bytes()
        for span in [d, *d['labels'], *((d['fix'] or {}).get('edits', []))]:
            a, b = span['start'], span['end']
            if a is None and span is d:
                assert all(d[k] is None for k in ('end', 'line', 'column', 'end_line', 'end_column')), d
                continue
            assert 0 <= a <= b <= len(data), (d['file'], span)
            lo, hi = position(data, a), position(data, b)  # also reject split UTF-8 scalars
            if span is d:
                assert (lo, hi) == ((d['line'], d['column']), (d['end_line'], d['end_column'])), d
    return report


def findings(report):
    # Version provenance may also be reported as an informational pack notice.
    return [d for d in report['diagnostics'] if not (d['code'].startswith('DBR-P') and d['severity'] == 'info')]


def refuse(proc):
    assert proc.returncode == 2 and proc.stderr.strip() and not proc.stdout.strip(), (
        proc.args, proc.returncode, proc.stdout, proc.stderr)


def run(binary):
    runner = Runner(binary)
    inventory = runner.run(['packs', 'list'])
    assert inventory.returncode == 0, inventory.stderr
    listed = sorted(row.split()[0] for row in inventory.stdout.decode().splitlines())
    manifests = [tomllib.loads(p.read_text('utf-8')) for p in sorted(PACKS.glob('*/pack.toml'))]
    assert len(manifests) >= 5 and sorted(m['id'] for m in manifests) == listed, ('pack inventory', listed)
    verified, older, newer = {}, {}, {}
    files, examples, type_fault, key_fault = {}, {}, {}, {}
    sites = 0
    max_depth = 0
    for m in manifests:
        tool = m['id']
        lo, hi = m['coverage']['verified']
        verified[tool] = hi
        # Nothing is older than numeric zero. Appending a positive component always exceeds hi.
        older[tool] = '0' if any(int(n) for n in lo.lstrip('vV').split('.')) else hi
        newer[tool] = hi + '.1'
        for f in m['file'].values():
            assert f['format'] == 'toml', f'need a law input generator for {f["format"]}'
            max_depth = max(max_depth, *(len(matching_path(p).parts) for p in f['match']))
            path = matching_path(f['match'][0])
            assert path not in files, ('ambiguous generated path', path)
            files[path] = tool
            path.parent.mkdir(exist_ok=True, parents=True)
            path.write_bytes(document({}))
            n, examples[path] = free_examples(f['root'])
            sites += n
            # Prefer an invalid array member over a simple value: the whole array is NOT its span.
            for fault in fault_cases(f['root']):
                if fault.code == 'DBR-K001':
                    key_fault.setdefault(path, fault)
                elif path not in type_fault or (fault.array_item and not type_fault[path].array_item):
                    type_fault[path] = fault
                if path in key_fault and path in type_fault and type_fault[path].array_item:
                    break
    assert sites, 'no free/open sites exercised'
    assert set(files.values()) == {files[p] for p in type_fault.keys() | key_fault.keys()}, 'no L3/L8 witness for a pack'

    # L1: poison files with real basenames, but deeper than any declared match pattern.
    poison = [HOME.joinpath(*(['outside'] * (max_depth + 1)), str(i), p.name) for i, p in enumerate(files)]
    for p in poison:
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(b'not even valid TOML = [')
    unmatched = frame(runner.check(poison, verified), {}, len(poison))
    assert not unmatched['diagnostics'], unmatched

    # L2: all explicit free, open remainder and each/free sites, including inside items/unions.
    for i in range(max(map(len, examples.values()))):
        for p, rows in examples.items():
            p.write_bytes(document(rows[i] if i < len(rows) else {}))
        clean = frame(runner.check(files, verified), files)
        assert not clean['diagnostics'], ('L2', i, clean)

    # L3: clean configurations stay clean, independent of version. A real fault must still
    # be reported. Compare that very fault against the pack's measured, in-range default.
    def check_versions(versions, standing):
        report = frame(runner.check(files, versions), files)
        for f in report['files']:
            want = standing
            if versions is older and older[f['tool']] == verified[f['tool']]:
                want = 'verified'
            assert f['standing'] == want, f
            if want == 'assumed-version':
                assert f['tool_version'] is None and f['version_source'] == 'unknown', f
            else:
                assert f['version_source'] == 'caller' and f['tool_version'] is not None, f
        return report

    versions = [(verified, 'verified'), (older, 'unverified-version'),
                (newer, 'unverified-version'), ({}, 'assumed-version')]
    for p in files:
        p.write_bytes(document({}))
    for vs, standing in versions:
        report = check_versions(vs, standing)
        assert not findings(report), ('L3 clean', standing, report)

    def stage(faults):
        for p in files:
            p.write_bytes(document(faults[p].fields if p in faults else {}))

    def exact(report, faults):
        seen = {}
        for d in findings(report):
            p = fixture_path(d['file'])
            assert p in faults and p not in seen, ('unexpected finding', d)
            case, source = faults[p], p.read_bytes()
            assert source.count(case.token) == 1, ('non-unique test oracle', p, case)
            a = source.index(case.token)
            assert (d['code'], d['start'], d['end']) == (case.code, a, a + len(case.token)), ('L8', p, case, d)
            seen[p] = RANK[d['severity']]
        assert seen.keys() == faults.keys(), ('missing findings', faults.keys() - seen.keys())
        return seen

    def compare_versions(cases):
        stage(cases)
        matched = check_versions(verified, 'verified')
        base = exact(matched, cases)
        for vs, standing in versions[1:]:
            severity = exact(check_versions(vs, standing), cases)
            if standing == 'assumed-version':
                assert severity == base, ('L3 assumed', severity, base)
            else:
                for p, got in severity.items():
                    outside = vs is newer or older[files[p]] != verified[files[p]]
                    assert got <= min(base[p], RANK['warning'] if outside else RANK['error']), ('L3', p, vs, got)
        return matched

    faults = key_fault | type_fault
    if key_fault and key_fault != faults:
        compare_versions(key_fault)
    matched = compare_versions(faults)

    # L4: change both discovery order and multiplicity, not the logical inputs. Compare raw
    # wire bytes, including the nonempty findings and skip count, never re-serialized JSON.
    paths = [*files, *poison]
    reference = runner.check(paths, verified)
    mixed = frame(reference, files, len(poison))
    assert mixed == (matched | {'skipped': len(poison)}), ('L1 changed matched report', mixed)
    shuffled = paths.copy()
    random.Random(271828).shuffle(shuffled)
    for order in (paths, paths[::-1], shuffled + shuffled, [Path('.')]):
        other = runner.check(order, verified)
        assert (other.returncode, other.stdout, other.stderr) == (reference.returncode, reference.stdout, reference.stderr), ('L4', order, other.stderr)

    # L6: a failed read alongside valid findings and an input refused before discovery must
    # not be published as clean OR as an ordinary completed-lint failure (status 1).
    missing = next(iter(faults))
    missing.unlink()
    refuse(runner.check([*(p for p in files if p != missing), missing], verified))
    refuse(runner.run(['check', '--request', '-', '--format', 'json'], b'{"schema":"wrong","paths":["."]}'))
    print(f'pack laws passed: {len(listed)} embedded packs, {len(files)} file schemas, {sites} free sites')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    binary = parser.parse_args().binary.resolve(strict=True)
    if not __debug__:
        parser.error('assertions must be enabled')
    with tempfile.TemporaryDirectory(prefix='deburr-pack-laws-') as tmp:
        os.chdir(tmp)
        run(binary)

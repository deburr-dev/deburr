"""Opt-in maintenance of deburr-dev/deburr. Inputs for writes come from a fresh live scan only."""

import base64
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
import tomllib
from urllib.parse import quote

REPO = 'deburr-dev/deburr'
ROOT = f'/repos/{REPO}'
PUBLIC = f'https://github.com/{REPO}.git'
TRUSTED = {'OWNER', 'MEMBER', 'COLLABORATOR'}
CHECKLIST = ('Review the linked watched files and parser/default changes. Exercise clean, typo and '
             'wrong-type cases at the new pin. Update citations, affected tables and fixtures; '
             'advance the revision and verified range only if justified. Refs #28.')


def need(ok, message):
    if not ok:
        raise ValueError(message)


def oid(value):
    need(isinstance(value, str) and re.fullmatch('[0-9a-f]{40}', value), 'invalid Git object ID')
    return value


def pages(get, path):
    sep = '&' if '?' in path else '?'
    for n in range(1, 65):
        rows = get(f'{ROOT}{path}{sep}per_page=100&page={n}')
        need(isinstance(rows, list) and len(rows) <= 100, 'invalid GitHub list page')
        yield from rows
        if len(rows) < 100:
            return
    raise ValueError('incomplete GitHub list')


def main_sha(get):
    ref = get(ROOT + '/git/ref/heads/main')
    need(ref['ref'] == 'refs/heads/main' and ref['object']['type'] == 'commit', 'invalid main ref')
    return oid(ref['object']['sha'])


def evidence(pack, get, scan):
    need(re.fullmatch('[a-z][a-z0-9_-]*', pack), 'expected a bundled pack ID, not a path')
    base = main_sha(get)
    path = f'packs/{pack}/pack.toml'
    entry = get(f'{ROOT}/contents/{path}?ref={base}')
    need(entry['type'] == 'file' and entry['path'] == path and entry['encoding'] == 'base64'
         and 'target' not in entry, 'expected a regular bundled manifest')
    data = base64.b64decode(entry['content'].replace('\n', ''), validate=True)
    blob = hashlib.sha1(f'blob {len(data)}\0'.encode() + data).hexdigest()
    need(entry['sha'] == blob and entry['size'] == len(data), 'manifest blob identity mismatch')
    manifest = tomllib.loads(data.decode())
    need(manifest['id'] == pack, 'manifest pack ID mismatch')
    report = {}
    report['status'] = scan(manifest, get, report)
    return base, data, report


def opportunity(report):
    if report['status'] == 'changed':
        if all(s['kind'] == 'schema' for s in report['sources'].values()):
            return 'blocked-importer-27'
        return 'refresh-issue'
    if report['status'] == 'unchanged':
        if any('pin_to_baseline' in s or 'symlinks' in s for s in report['sources'].values()):
            return 'review-citation-baseline'
        return 'range-pr'
    return 'none'


def post(method, path, payload=None):
    # gh credentials and the API host are independent of the caller's git remote.
    args = ['gh', 'api', '--hostname', 'github.com', '--method', method, ROOT + path]
    if payload is not None:
        args.extend(['--input', '-'])
    p = subprocess.run(args, input=json.dumps(payload) if payload is not None else '',
                       text=True, capture_output=True, timeout=45)
    need(p.returncode == 0, f'{method} {path} failed (check GitHub before retrying): {p.stderr.strip()}')
    return json.loads(p.stdout) if p.stdout.strip() else None


def changed_links(report):
    for step in report['releases']:
        for ch in step['changes']:
            path = ch['path']
            anchor = hashlib.sha256(path.encode()).hexdigest()
            yield f"{step['compare']}#diff-{anchor}", f"{step['tag']}: {quote(path, safe='/._-')}"


def tracker_plan(get, report):
    pack = report['pack']
    marker = f'<!-- deburr-packs-watch:{pack} -->'
    issues = [i for i in pages(get, '/issues?state=all') if 'pull_request' not in i
              and marker in (i['body'] or '').splitlines()]
    need(len(issues) <= 1, 'ambiguous tracker markers; reconcile manually')
    known = set()
    number, state = None, None
    if issues:
        issue, = issues
        number, state = issue['number'], issue['state']
        need(type(number) is int and number > 0 and state in ('open', 'closed')
             and issue['author_association'] in TRUSTED, 'untrusted or invalid tracker')
        if issue.get('state_reason') == 'not_planned' or any(
                label['name'] == 'declined' for label in issue.get('labels', [])):
            return {'action': 'declined', 'issue': number}
        # Preserve every human note. #85 predates this command; its original body
        # already links each exact commit comparison + watched path hash.
        notes = [issue, *pages(get, f'/issues/{number}/comments')]
        for note in notes:
            if note['author_association'] in TRUSTED:
                known.update(re.findall(r'https://github\.com/[\w./-]+#diff-[0-9a-f]{64}(?![0-9a-f])',
                                        note['body'] or ''))
    links = [f'- [{label}]({url})' for url, label in changed_links(report) if url not in known]
    if not links:
        return {'action': 'already-tracked', 'issue': number}
    body = '\n'.join([marker, 'Changed watched files (including intervening releases):', '',
                      *links, '', CHECKLIST])
    need(len(body.encode()) <= 60_000, 'refresh evidence exceeds issue size; review manually')
    if number is not None:
        return {'action': 'reopen-and-append' if state == 'closed' else 'append', 'issue': number, 'body': body}
    milestones = [m['number'] for m in pages(get, '/milestones?state=open') if m['title'] == 'Packs']
    need(len(milestones) == 1, 'expected one open Packs milestone; refusing untracked work')
    return {'action': 'create-issue', 'issue': None, 'body': body, 'milestone': milestones[0]}


def notify(get, report, fresh, write=post):
    plan = tracker_plan(get, report)
    if plan['action'] in ('already-tracked', 'declined'):
        return plan
    pack = report['pack']
    # Issue creation and comment POST have no uniqueness key. GitHub atomically
    # creates a repository-unique label. Even two independent Buildbots cannot
    # both pass this point. Never steal a stale reservation after a lost reply.
    lock = 'deburr-watch-lock-' + hashlib.sha256(pack.encode()).hexdigest()[:24]
    fresh()
    write('POST', '/labels', {'name': lock, 'color': 'ededed',
                              'description': 'Temporary packs_watch writer reservation; see CONTRIBUTING.md'})
    # A read failure is safe to retry; an ambiguous write is not. Leave the lock
    # in place for the maintainer if a mutation might have been accepted.
    uncertain = False
    try:
        plan = tracker_plan(get, report)
        if plan['action'] not in ('already-tracked', 'declined'):
            fresh()
            uncertain = True
            n = plan['issue']
            if n is None:
                created = write('POST', '/issues', {'title': f'Refresh the {pack} pack against upstream changes',
                                'body': plan['body'], 'milestone': plan['milestone'],
                                'labels': ['enhancement', 'area/model', 'size/M',
                                                                  'pack', 'pack-refresh']})
                n = created['number']
            else:
                if plan['action'] == 'reopen-and-append':
                    write('PATCH', f'/issues/{n}', {'state': 'open'})
                write('POST', f'/issues/{n}/comments', {'body': plan['body']})
            plan = {'action': plan['action'], 'issue': n}
            uncertain = False
    finally:
        if not uncertain:
            write('DELETE', '/labels/' + lock)
    return plan


def change_range(data, upper):
    # Parse and compare the whole TOML value after two surgical substitutions.
    # An unfamiliar spelling is a manual refresh, not permission to reserialize.
    text = data.decode()
    expected = tomllib.loads(text)
    rev = expected['revision']
    lo, old = expected['coverage']['verified']
    need(type(rev) is int and rev > 0 and re.fullmatch(r'[0-9]+(?:\.[0-9]+)*', upper),
         'invalid pack revision or upper bound')
    expected['revision'] += 1
    expected['coverage']['verified'][1] = upper
    text, nr = re.subn(rf'^revision = {rev}$', f'revision = {rev + 1}', text, flags=re.M)
    source = f'verified = ["{lo}", "{old}"]'
    text, nv = re.subn('^' + re.escape(source) + '$', f'verified = ["{lo}", "{upper}"]', text, flags=re.M)
    need((nr, nv) == (1, 1) and tomllib.loads(text) == expected, 'not a narrow manifest change')
    return text


def execute(cwd, *args):
    # Do not inherit git worktrees, index overrides, hooks, Cargo wrappers or
    # tokens. Only trusted deburr main is checked out. Upstream stays Git data.
    env = {k: os.environ[k] for k in ('PATH', 'HOME', 'CARGO_HOME', 'RUSTUP_HOME') if k in os.environ}
    env.update(GIT_CONFIG_NOSYSTEM='1', GIT_CONFIG_GLOBAL=os.devnull, GIT_TERMINAL_PROMPT='0',
               GIT_CONFIG_COUNT='1', GIT_CONFIG_KEY_0='core.hooksPath', GIT_CONFIG_VALUE_0=os.devnull,
               CARGO_NET_OFFLINE='true', RUSTUP_AUTO_INSTALL='0', PYTHONDONTWRITEBYTECODE='1')
    result = subprocess.run(args, cwd=cwd, env=env, text=True, capture_output=True,
                            stdin=subprocess.DEVNULL, timeout=300)
    need(result.returncode == 0, f'{args[0]} failed: {result.stderr.strip()} {result.stdout.strip()}')
    return result.stdout


def normalize_fixture(text, pack, revision):
    report = json.loads(text)
    for file in report['files']:
        need(file['tool'] == pack and file.pop('pack_revision') == revision, 'wrong fixture revision')
    digests = set()
    for p in report['packs']:
        digest = p.pop('sha256')
        need(p['id'] == pack and p.pop('revision') == revision and p['source'] == 'embedded'
             and re.fullmatch('[0-9a-f]{64}', digest), 'wrong embedded fixture provenance')
        digests.add(digest)
    need(bool(report['files']) == bool(report['packs']), 'missing embedded fixture provenance')
    return report, digests


def check_upper(work, binary, clean, pack, upper, standing):
    # Exercise the proposed upper bound, not just the lower-bound fixture defaults.
    file, = json.loads((clean / 'expected.json').read_bytes())['files']
    path = Path(file['path'])
    need(path.parts[:2] == ('home', '.config') and '..' not in path.parts, 'unexpected fixture layout')
    target = work / path
    target.parent.mkdir(exist_ok=True, parents=True)
    target.write_bytes((clean / path.name).read_bytes())
    result = subprocess.run([binary, 'check', '--layout', 'home=home', '--tool-version', f'{pack}={upper}',
                             '--format', 'json', '--', path], cwd=work, capture_output=True, timeout=10,
                            stdin=subprocess.DEVNULL, env={'HOME': str(work / 'home'), 'PATH': '',
                            'XDG_CONFIG_HOME': str(work / 'home/.config'), 'CI': 'true', 'NO_COLOR': '1'})
    need(result.returncode in (0, 1) and not result.stderr, 'could not check the new upper bound')
    actual, = json.loads(result.stdout)['files']
    need((actual['tool'], actual['path'], actual['tool_version'], actual['version_source'], actual['standing'])
         == (pack, str(path), upper, 'caller', standing), 'unexpected standing at the new upper bound')


def candidate(work, base, data, report):
    pack = report['pack']
    upper = report['releases'][-1]['tag'].lstrip('vV')
    repo = work / 'checkout'
    execute(work, 'git', 'clone', '--no-checkout', '--no-tags', '--single-branch', '--branch', 'main',
            '--depth=1', '--template=', '--', PUBLIC, repo)
    need(execute(repo, 'git', 'rev-parse', 'HEAD').strip() == base, 'main moved before checkout')
    execute(repo, 'git', 'checkout', '--detach', base)
    need(not execute(repo, 'git', 'status', '--porcelain'), 'dirty proposal checkout')
    manifest = Path('packs') / pack / 'pack.toml'
    target = repo / manifest
    need(target.resolve() == target and target.read_bytes() == data, 'checkout manifest does not match scan')
    revision = tomllib.loads(data.decode())['revision']
    edits = {manifest.as_posix(): change_range(data, upper)}
    fixtures = sorted(target.parent.glob('fixtures/*/expected.json'))
    need(fixtures and all(p.resolve() == p for p in fixtures), 'missing or linked fixture reports')
    before = {p: normalize_fixture(p.read_text(), pack, revision) for p in fixtures}
    build = ('cargo', 'build', '--frozen', '-p', 'deburr', '--target-dir', work / 'target')
    binary = work / 'target/debug/deburr'
    replay = (sys.executable, '-I', 'e2e/pack_fixtures.py', binary, '--pack', pack)
    clean = target.parent / 'fixtures/clean'
    execute(repo, *build)
    execute(repo, *replay)  # Refuse pre-existing stale goldens.
    check_upper(work, binary, clean, pack, upper, 'unverified-version')
    target.write_text(edits[manifest.as_posix()])
    execute(repo, *build)
    check_upper(work, binary, clean, pack, upper, 'verified')
    execute(repo, *replay, '--write')
    old_digests, new_digests = set(), set()
    for path, (old_report, previous) in before.items():
        text = path.read_text()
        new_report, current = normalize_fixture(text, pack, revision + 1)
        need(new_report == old_report, f'{path.name}: non-provenance changes require manual review')
        old_digests.update(previous)
        new_digests.update(current)
        if current:
            edits[path.relative_to(repo).as_posix()] = text
    need(len(old_digests) == len(new_digests) == 1 and old_digests != new_digests,
         'regeneration did not produce a distinct embedded pack digest')
    changed = set(execute(repo, 'git', 'diff', '--name-only', '-z').rstrip('\0').split('\0'))
    need(changed == edits.keys() and not execute(repo, 'git', 'ls-files', '--others', '--exclude-standard'),
         'proposal contains unexpected files')
    execute(repo, 'git', 'add', '--', *edits)
    return edits, oid(execute(repo, 'git', 'write-tree').strip()), (old_digests.pop(), new_digests.pop())


def pr_identity(report):
    raw = json.dumps(report, sort_keys=True, separators=(',', ':')).encode()
    return f'<!-- deburr-packs-range:{report["pack"]}:{hashlib.sha256(raw).hexdigest()} -->'


def range_plan(get, report):
    pack = report['pack']
    head = 'packs/' + pack
    existing = pages(get, f'/pulls?state=all&base=main&head=deburr-dev:{head}')
    for pr in existing:
        if pr['head']['repo'] and pr['head']['repo']['full_name'] == REPO and pr['head']['ref'] == head:
            if pr['state'] == 'open' or pr_identity(report) in (pr['body'] or '').splitlines():
                return {'action': 'already-proposed', 'pr': pr['number']}
    return {'action': 'propose-range', 'head': head}


def propose(get, base, data, report, fresh, write=post):
    plan = range_plan(get, report)
    if plan['action'] == 'already-proposed':
        return plan
    with TemporaryDirectory(prefix='deburr-pack-range-') as directory:
        edits, expected_tree, (old, new) = candidate(Path(directory), base, data, report)
    fresh()  # Do not publish output of a build against a superseded input.
    plan = range_plan(get, report)
    if plan['action'] == 'already-proposed':
        return plan
    head = plan['head']
    ref = f'refs/heads/{head}'

    def heads():
        return [oid(r['object']['sha']) for r in get(ROOT + '/git/matching-refs/heads/' + head)
                if r['ref'] == ref and r['object']['type'] == 'commit']

    pack = report['pack']
    upper = report['releases'][-1]['tag']
    title = f'pack: extend {pack} verified range through {upper}'
    tip = heads()
    if tip:
        # A POST /pulls may have failed after branch creation. Reuse only the
        # identical, single-parent candidate; never reset a human/bot branch.
        commit, = tip
        actual = get(f'{ROOT}/git/commits/{commit}')
        need(actual['sha'] == commit and actual['tree']['sha'] == expected_tree
             and [p['sha'] for p in actual['parents']] == [base], 'occupied bot branch; inspect manually')
    else:
        parent_tree = oid(get(f'{ROOT}/git/commits/{base}')['tree']['sha'])
        tree = write('POST', '/git/trees', {'base_tree': parent_tree, 'tree': [
            {'path': path, 'mode': '100644', 'type': 'blob', 'content': text} for path, text in edits.items()]})
        need(tree['sha'] == expected_tree, 'published tree differs from isolated candidate')
        commit = oid(write('POST', '/git/commits', {'message': title + '\n\nRefs #28',
                           'tree': expected_tree, 'parents': [base]})['sha'])
        need(main_sha(get) == base, 'main moved before branch creation')
        write('POST', '/git/refs', {'ref': ref, 'sha': commit})  # create only; no update/force
    need(main_sha(get) == base and heads() == [commit], 'main or proposal head moved')
    links = '\n'.join('- ' + step['compare'] for step in report['releases'])
    body = (f'{pr_identity(report)}\n## what\nExtend {pack} through {upper}; no table edits.\n\n'
            f'## why\nEvery watched transition was unchanged. Refs #28.\n{links}\n\n'
            '## how\nOnly the data revision, upper bound and embedded fixture provenance change.\n\n'
            '## evidence\nBuilt deburr offline at the base and candidate in a clean checkout. '
            'Matched base fixtures; captured candidate reports with `e2e/pack_fixtures.py`. '
            f'At {upper}, the caller-version check changed `unverified-version` → `verified`. '
            f'Observed embedded pack SHA-256 (before/after):\n```\n{old}\n{new}\n```\n\n'
            '## checklist\n- [ ] Maintainer: review the diff and run `scripts/gate` and any applicable '
            'upstream oracle before merging. Neither ran here. No upstream code was executed.')
    pr = write('POST', '/pulls', {'title': title, 'base': 'main', 'head': head, 'body': body})
    return {'action': 'proposed', 'pr': pr['number']}


def maintain(mode, pack, client, scan):
    # No report/replay/manifest/remote/checkout parameters on this surface.
    get = client()
    base, data, report = evidence(pack, get, scan)
    action = opportunity(report)
    out = {'pack': pack, 'base': base, 'report': report}

    def fresh():
        need(evidence(pack, client(), scan) == (base, data, report), 'main or upstream evidence changed')

    if action == 'refresh-issue' and mode == 'notify':
        plan = notify(get, report, fresh)
    elif action == 'range-pr' and mode == 'propose_range':
        plan = propose(get, base, data, report, fresh)
    elif mode == 'plan' and action == 'refresh-issue':
        plan = tracker_plan(get, report)
    elif mode == 'plan' and action == 'range-pr':
        plan = range_plan(get, report)
    else:
        plan = {'action': action, 'applied': False}
    return {**out, 'plan': plan}

"""Offline maintainer actions, including a real isolated range proposal and no live writes."""

import base64
import hashlib
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import tomllib
import unittest
from unittest.mock import patch

sys.dont_write_bytecode = True
import packs_watch_actions as watch

ROOT = Path(__file__).resolve().parents[1]
A = 'a4c2ee46b4341872e7b74688b604cb065da91e40'
B = 'c5604ebfc65f122de773fa708156844e8a44270b'
C = 'c' * 40
COMPARE = f'https://github.com/atuinsh/atuin/compare/{A}..{B}'
LINK = COMPARE + '#diff-13ee4b2252c9e516a0547f2891aa2105c3ca71c6d7a1e682c69be97998dfc87e'
LEGACY = f'<!-- deburr-packs-watch:atuin -->\nHuman review notes\n- [`Cargo.lock`]({LINK})'


def drift():
    return {'pack': 'atuin', 'status': 'changed', 'sources': {'src': {'kind': 'source'}},
            'releases': [{'tag': 'v18.26.0', 'commit': B, 'compare': COMPARE,
                          'changes': [{'path': 'Cargo.lock'}]}]}


def issue(body=LEGACY):
    return {'state': 'open', 'number': 85, 'body': body, 'author_association': 'OWNER'}


class Tracker:
    def __init__(self, *issues):
        self.issues = list(issues)
        self.comments = []
        self.locked = False
        self.calls = []

    def get(self, path):
        if path == watch.ROOT + '/issues?state=all&per_page=100&page=1':
            return self.issues
        if path == watch.ROOT + '/milestones?state=open&per_page=100&page=1':
            return [{'title': 'Packs', 'number': 10}]
        if path == watch.ROOT + '/issues/85/comments?per_page=100&page=1':
            return self.comments
        raise AssertionError(path)

    def write(self, method, path, data=None):
        self.calls.append((method, path))
        if (method, path) == ('POST', '/labels') and not self.locked:
            self.lock_name = data['name']
            self.locked = True
        elif method == 'DELETE' and path == '/labels/' + self.lock_name and self.locked:
            self.locked = False
        elif (method, path) == ('POST', '/issues') and self.locked:
            assert data['milestone'] == 10
            self.issues.append(issue(data['body']))
            return self.issues[-1]
        elif (method, path) == ('POST', '/issues/85/comments') and self.locked:
            self.comments.append({'body': data['body'], 'author_association': 'MEMBER'})
        elif (method, path) == ('PATCH', '/issues/85') and self.locked:
            assert data == {'state': 'open'}
            self.issues[0]['state'] = 'open'
        else:
            raise ValueError(f'refused {method} {path}')

    def apply(self, report=None, fresh=lambda: None):
        return watch.notify(self.get, report or drift(), fresh, self.write)


class Notifications(unittest.TestCase):
    def test_original_atuin_body_needs_no_write_even_if_closed(self):
        backend = Tracker(issue())
        for state in ('open', 'closed'):
            backend.issues[0]['state'] = state
            self.assertEqual(backend.apply(), {'action': 'already-tracked', 'issue': 85})
            self.assertEqual(backend.calls, [])
            self.assertEqual(backend.issues[0]['body'], LEGACY)

    def test_declined_tracker_is_not_reopened_for_new_evidence(self):
        for disposition in ({'state_reason': 'not_planned'}, {'labels': [{'name': 'declined'}]}):
            backend = Tracker(dict(issue('<!-- deburr-packs-watch:atuin -->'), state='closed', **disposition))
            self.assertEqual(backend.apply(), {'action': 'declined', 'issue': 85})
            self.assertEqual(backend.calls, [])

    def test_one_tracker_and_one_append_for_an_intervening_revert(self):
        backend = Tracker()
        backend.apply()
        backend.apply()
        tracker, = backend.issues
        self.assertIn(LINK, tracker['body'])
        original = tracker['body'] + '\nMaintainer annotation.'
        tracker.update(state='closed', body=original)
        report = drift()
        revert = COMPARE.replace(A, B).replace(f'..{B}', f'..{C}')
        report['releases'].append({'tag': 'v18.27', 'commit': C, 'compare': revert,
                                   'changes': [{'path': 'Cargo.lock'}]})
        backend.apply(report)
        self.assertEqual(tracker['body'], original)
        self.assertEqual(tracker['state'], 'open')
        note, = backend.comments
        self.assertIn(revert, note['body'])
        self.assertNotIn(COMPARE, note['body'])
        calls = list(backend.calls)
        backend.apply(report)
        self.assertEqual(backend.calls, calls)
        self.assertEqual(calls.count(('POST', '/issues')), 1)

    def test_concurrent_creator_is_discovered_under_exclusive_reservation(self):
        backend = Tracker()
        def other_writer():
            backend.issues[:] = [issue()]
        result = backend.apply(fresh=other_writer)
        self.assertEqual(result['action'], 'already-tracked')
        self.assertNotIn(('POST', '/issues'), backend.calls)
        backend = Tracker()
        backend.locked = True
        with self.assertRaisesRegex(ValueError, '/labels'):
            backend.apply()
        self.assertEqual(backend.issues, [])
        self.assertTrue(backend.locked)

    def test_ambiguous_write_reserves_tracker_until_reconciliation(self):
        backend = Tracker()
        def lose_response(method, path, data=None):
            backend.write(method, path, data)
            if path == '/issues':
                raise TimeoutError('reply lost')
        with self.assertRaises(TimeoutError):
            watch.notify(backend.get, drift(), lambda: None, lose_response)
        self.assertTrue(backend.locked)
        self.assertEqual(backend.apply()['action'], 'already-tracked')
        self.assertEqual(len(backend.issues), 1)

    def test_stale_or_untrusted_evidence_never_notifies(self):
        backend = Tracker()
        def stale():
            raise ValueError('upstream tag moved')
        with self.assertRaisesRegex(ValueError, 'moved'):
            backend.apply(fresh=stale)
        self.assertEqual(backend.calls, [])
        backend.issues = [dict(issue(), author_association='NONE')]
        with self.assertRaisesRegex(ValueError, 'untrusted'):
            backend.apply()
        backend.issues = [issue(), dict(issue(), number=86)]
        with self.assertRaisesRegex(ValueError, 'ambiguous'):
            backend.apply()
        self.assertEqual(backend.calls, [])

    def test_replay_and_manifests_cannot_authorize_writes(self):
        for flag in ('--notify', '--propose-range'):
            for args in (['--replay', '/nonexistent'], ['packs/atuin/pack.toml']):
                p = subprocess.run([sys.executable, ROOT/'scripts/packs_watch', flag, 'atuin', *args],
                                   cwd=ROOT, capture_output=True, text=True, timeout=5,
                                   env={'PATH': '', 'https_proxy': 'http://127.0.0.1:9'})
                self.assertEqual(p.returncode, 2)
                self.assertIn('live evidence only', p.stderr)

    def test_opportunities_distinguish_mixed_reviews_from_a_real_importer(self):
        report = drift()
        report['sources'] = {'schema': {'kind': 'schema'}}
        self.assertEqual(watch.opportunity(report), 'blocked-importer-27')
        report['sources']['overlays'] = {'kind': 'docs'}
        self.assertEqual(watch.opportunity(report), 'refresh-issue')
        for status in ('unknown', 'no-new-release'):
            report['status'] = status
            self.assertEqual(watch.opportunity(report), 'none')
        report['status'] = 'unchanged'
        self.assertEqual(watch.opportunity(report), 'range-pr')
        for key in ('pin_to_baseline', 'symlinks'):
            report['sources']['schema'][key] = ['x']
            self.assertEqual(watch.opportunity(report), 'review-citation-baseline')
            del report['sources']['schema'][key]

    def test_public_main_blob_must_match_its_git_identity(self):
        data = (ROOT/'packs/atuin/pack.toml').read_bytes()
        ref = {'ref': 'refs/heads/main', 'object': {'type': 'commit', 'sha': A}}
        manifest = {'content': base64.b64encode(data).decode(), 'encoding': 'base64',
                    'size': len(data), 'path': 'packs/atuin/pack.toml', 'type': 'file', 'sha': B}
        db = {watch.ROOT + '/git/ref/heads/main': ref,
              watch.ROOT + '/contents/packs/atuin/pack.toml?ref=' + A: manifest}
        with self.assertRaisesRegex(ValueError, 'identity'):
            watch.evidence('atuin', db.__getitem__, self.fail)
        manifest['sha'] = hashlib.sha1(f'blob {len(data)}\0'.encode() + data).hexdigest()
        def no_release(_, __, report):
            report.update(pack='atuin')
            return 'no-new-release'
        out = watch.maintain('notify', 'atuin', lambda: db.__getitem__, no_release)
        self.assertEqual(out['plan'], {'action': 'none', 'applied': False})


class RangePublication(unittest.TestCase):
    def setUp(self):
        self.report = drift()
        self.report.update(status='unchanged')
        self.report['releases'][0]['changes'] = []
        self.heads = []
        self.prs = []
        self.calls = []
        self.tree = '1' * 40
        self.main = A

    def get(self, path):
        paths = {watch.ROOT+'/git/ref/heads/main': {'ref': 'refs/heads/main', 'object': {'sha': self.main, 'type': 'commit'}},
                 watch.ROOT+'/pulls?state=all&base=main&head=deburr-dev:packs/atuin&per_page=100&page=1': self.prs,
                 watch.ROOT+'/git/matching-refs/heads/packs/atuin': self.heads,
                 watch.ROOT+'/git/commits/'+A: {'tree': {'sha': '0' * 40}},
                 watch.ROOT+'/git/commits/'+C: {'sha': C, 'tree': {'sha': self.tree}, 'parents': [{'sha': A}]}}
        return paths[path]

    def write(self, method, path, payload):
        self.calls.append((method, path))
        self.assertEqual(method, 'POST')
        if path == '/git/trees':
            return {'sha': self.tree}
        if path == '/git/commits':
            return {'sha': C}
        if path == '/git/refs':
            self.assertEqual(self.heads, [])
            self.heads.append({'ref': payload['ref'], 'object': {'sha': payload['sha'], 'type': 'commit'}})
            return
        if path == '/pulls':
            self.prs.append({'head': {'repo': {'full_name': watch.REPO}, 'ref': payload['head']},
                             'body': payload['body'], 'state': 'open', 'number': 91})
            return self.prs[-1]
        self.fail(path)

    def apply(self, fresh=lambda: None, write=None):
        # Test the publication protocol independently of compiling the isolated candidate below.
        with patch.object(watch, 'candidate', return_value=({}, '1'*40, ('2'*64, '3'*64))):
            return watch.propose(self.get, A, b'', self.report, fresh, write or self.write)

    def test_recover_after_branch_creation_without_duplicate_pr_or_force(self):
        def fail(method, path, payload):
            if path == '/pulls':
                raise TimeoutError('no PR created')
            return self.write(method, path, payload)
        with self.assertRaises(TimeoutError):
            self.apply(write=fail)
        self.assertEqual(self.apply(), {'action': 'proposed', 'pr': 91})
        for state in ('open', 'closed'):
            self.prs[0]['state'] = state
            self.assertEqual(self.apply(), {'action': 'already-proposed', 'pr': 91})
        self.assertEqual(self.calls, [('POST', p) for p in ('/git/trees', '/git/commits', '/git/refs', '/pulls')])

    def test_wrong_tree_or_stale_upstream_fails_closed(self):
        def moved():
            raise ValueError('inputs moved')
        with self.assertRaisesRegex(ValueError, 'moved'):
            self.apply(fresh=moved)
        self.assertEqual(self.calls, [])
        self.heads = [{'ref': 'refs/heads/packs/atuin', 'object': {'sha': C, 'type': 'commit'}}]
        self.tree = B
        with self.assertRaisesRegex(ValueError, 'occupied'):
            self.apply()
        self.assertEqual(self.calls, [])


class IsolatedRange(unittest.TestCase):
    def test_clean_clone_builds_real_reports_and_leaves_dirty_source_untouched(self):
        # Local-only transport to a temporary `main`. Use the actual crate sources,
        # fixture runner and pack inputs. No gh, remote refs or external tool binary.
        with TemporaryDirectory() as tmp:
            work = Path(tmp)
            source = work / 'origin'
            # Clone the complete committed product, including build-script inputs such as
            # rules.toml. The proposal must ignore any dirty files in the caller's checkout.
            watch.execute(work, 'git', 'clone', '--no-local', '--no-tags', '--no-checkout',
                          '--template=', '--', ROOT, source)
            git = lambda *args: watch.execute(source, 'git', *args).strip()
            git('checkout', '-B', 'main', 'HEAD')
            base = git('rev-parse', 'HEAD')
            path = Path('packs/helix/pack.toml')
            data = (source/path).read_bytes()
            (source/path).write_bytes(b'human in-progress edit')
            manifest = tomllib.loads(data.decode())
            version = manifest['coverage']['verified'][1] + '.1'
            report = {'pack': 'helix', 'releases': [{'tag': 'v'+version}]}
            with patch.object(watch, 'PUBLIC', source.as_uri()):
                edits, tree, (before, after) = watch.candidate(work, base, data, report)
            self.assertEqual((source/path).read_bytes(), b'human in-progress edit')
            self.assertNotEqual(tree, git('rev-parse', 'HEAD^{tree}'))
            manifest['coverage']['verified'][1] = version
            manifest['revision'] += 1
            self.assertEqual(tomllib.loads(edits.pop(str(path))), manifest)
            self.assertNotEqual(before, after)
            self.assertTrue(edits)
            for name, text in edits.items():
                self.assertRegex(name, r'^packs/helix/fixtures/[^/]+/expected\.json$')
                old, new = json.loads((source/name).read_text()), json.loads(text)
                self.assertEqual(old['packs'][0]['sha256'], before)
                self.assertEqual(new['packs'][0]['sha256'], after)
                old['packs'][0]['sha256'] = after
                old['packs'][0]['revision'] += 1
                old['files'][0]['pack_revision'] += 1
                self.assertEqual(new, old)


if __name__ == '__main__':
    unittest.main()

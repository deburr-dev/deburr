"""Offline end-to-end cases for the maintainer command; no upstream binaries or tokens."""

import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

WATCH = Path(__file__).with_name('packs_watch')
ROOT = '/repos/example/tool'
A, B, C, D = [c * 40 for c in 'abcd']
ROOT_TREE = dict(zip((A, B, C, D), (c * 40 for c in '1234'), strict=True))
MANIFEST = '''pack = 1
id = "example"
[tool]
upstream = "github:example/tool"
[coverage]
verified = ["1.00", "1.00"]
[source.parser]
kind = "source"
rev = "v1"
watch = ["config/parser.rs", "options.json"]
'''


def tags(*pairs):
    return [{'name': tag, 'commit': {'sha': commit}} for tag, commit in pairs]


def blob(path, oid=A, mode='100644'):
    return {'path': path, 'mode': mode, 'type': 'blob', 'sha': oid}


def tree(*entries):
    return {'truncated': False, 'tree': list(entries)}


def page(n):
    return f'{ROOT}/tags?per_page=100&page={n}'


def at(commit):
    return f'{ROOT}/git/trees/{ROOT_TREE[commit]}?recursive=1'


class PackWatch(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.directory = Path(self.temp.name)
        self.path = self.directory / 'pack.toml'
        self.path.write_text(MANIFEST)
        self.original = tree(blob('config/parser.rs'), blob('options.json'))
        self.data = {page(1): tags(('V2', B), ('v1', A), ('v3-beta', C)), page(2): [],
                     at(A): self.original, at(B): self.original}

    def run_scan(self, code):
        replay = self.directory / 'responses.json'
        responses = self.data.copy()
        for commit, oid in ROOT_TREE.items():
            responses.setdefault(f'{ROOT}/git/commits/{commit}', {'sha': commit, 'tree': {'sha': oid}})
            if at(commit) in responses:
                responses[at(commit)] = {'sha': oid, **responses[at(commit)]}
        replay.write_text(json.dumps(responses))
        result = subprocess.run([sys.executable, WATCH, '--replay', replay, self.path],
                                capture_output=True, text=True, check=False, timeout=5)
        self.assertEqual(result.returncode, code, result.stderr + result.stdout)
        return json.loads(result.stdout)

    def test_unchanged_release_with_unrelated_edits(self):
        self.data[at(B)] = tree(*self.original['tree'], blob('unrelated', C))
        self.path.write_text(MANIFEST.replace('github:example/tool', 'example/tool'))
        report = self.run_scan(0)
        self.assertEqual(report['status'], 'unchanged')
        self.assertEqual([(r['tag'], r['changes']) for r in report['releases']], [('V2', [])])

    def test_intermediate_mode_and_rename_then_revert(self):
        self.data[page(1)] = tags(('3', C), ('v1', A))
        self.data[page(2)] = tags(('V2', B))  # nonchronological, not all on the first page
        self.data[page(3)] = []
        self.data[at(B)] = tree(blob('config/parser.rs', mode='100755'), blob('renamed.json'))
        self.data[at(C)] = self.original
        report = self.run_scan(1)
        self.assertEqual(report['status'], 'changed')
        steps = report['releases']
        self.assertEqual([r['tag'] for r in steps], ['V2', '3'])
        for step in steps:
            self.assertEqual([ch['path'] for ch in step['changes']], ['config/parser.rs', 'options.json'])
            for ch in step['changes']:
                self.assertEqual(ch['sources'], ['parser'])
        mode, removed = steps[0]['changes']
        self.assertEqual((mode['before']['mode'], mode['after']['mode']), ('100644', '100755'))
        self.assertIsNone(removed['after'])
        for change, revert in zip(steps[0]['changes'], steps[1]['changes'], strict=True):
            self.assertEqual((change['after'], change['before']), (revert['before'], revert['after']))

    def test_historical_citation_is_not_release_baseline(self):
        self.path.write_text(MANIFEST + '''\n[source.history]
kind = "docs"
rev = "v0.9"
watch = ["history.md"]
''')
        self.data[page(1)].append(tags(('v0.9', D))[0])
        self.data[at(D)] = tree(blob('history.md', D))
        report = self.run_scan(0)
        pin = report['sources']['history']
        self.assertFalse(pin['at_verified_tag'])
        self.assertIsNone(pin['pin_to_baseline']['history.md']['verified'])
        self.assertEqual(report['status'], 'unchanged')
        # Its later reappearance *is* release drift, against verified absence.
        self.data[at(B)] = tree(*self.original['tree'], blob('history.md', D))
        change, = self.run_scan(1)['releases'][0]['changes']
        self.assertEqual((change['path'], change['before'], change['sources']), ('history.md', None, ['history']))

    def test_aliases_of_baseline_or_later_release_are_unknown(self):
        for alias in ('1.0.0', '02.0'):
            with self.subTest(alias=alias):
                self.data[page(2)] = tags((alias, C))
                self.data[page(3)] = []
                report = self.run_scan(2)
                self.assertIn('ambiguous release tags', report['error'])

    def test_incomplete_evidence_is_never_unchanged(self):
        for patch, reason in [({page(1): tags(('2', B))}, 'no numeric tag'),
                              ({page(1): [{'name': 'v1'}]}, 'commit'),
                              ({at(A): tree(blob('config/parser.rs'))}, 'cited file absent'),
                              ({at(B): {'tree': []}}, 'truncated'),
                              ({at(B): {'truncated': False}}, "'tree'"),
                              ({at(B): {**self.original, 'sha': C}}, 'tree response does not match'),
                              ({f'{ROOT}/git/commits/{B}': {'sha': B}}, "'tree'"),
                              ({at(B): {**self.original, 'truncated': True}}, 'truncated Git tree'),
                              ({at(B): tree({'path': 'options.json', 'type': 'blob'})}, 'mode'),
                              ({at(B): tree({'path': 'options.json', 'type': 'blob', 'mode': '100644'})}, 'sha'),
                              ({page(2): tags(('v1', A))}, 'repeated tag')]:
            with self.subTest(reason=reason):
                old = self.data.copy()
                self.data.update(patch)
                report = self.run_scan(2)
                self.assertEqual(report['status'], 'unknown')
                self.assertIn(reason, report['error'])
                self.data = old

    def test_unresolved_source_even_with_no_later_tag(self):
        self.data[page(1)] = tags(('v1', A))
        self.assertEqual(self.run_scan(0)['status'], 'no-new-release')
        self.path.write_text(MANIFEST.replace('rev = "v1"', 'rev = "v0.9"'))
        self.assertIn('no tag', self.run_scan(2)['error'])

    def test_unavailable_later_tree_preserves_known_change(self):
        self.data[page(1)].append(tags(('3', C))[0])
        self.data[at(B)] = tree(blob('options.json', oid=B))
        report = self.run_scan(2)
        self.assertIn(at(C), report['error'])
        _, edited = report['releases'][0]['changes']
        self.assertEqual((edited['before']['sha'], edited['after']['sha']), (A, B))

    def test_repository_is_not_an_arbitrary_url_or_relative_path(self):
        for invalid in ('example/..', 'https://example.org/r', 'example/repo?key=1'):
            with self.subTest(invalid=invalid):
                self.path.write_text(MANIFEST.replace('github:example/tool', invalid))
                self.assertIn('expected GitHub owner/repo', self.run_scan(2)['error'])


if __name__ == '__main__':
    unittest.main()

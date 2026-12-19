#!/usr/bin/env python3
# Good Boy release notes from v4/CHANGELOG.md: python3 v4-notes.py 4.1.0 > notes.md
# The version's own notes, with the topic notes that came with it (## Topic -> ### Topic), the members-only summary left out.
import re, sys

version = sys.argv[1].lstrip('v')
path = sys.argv[2] if len(sys.argv) > 2 else 'v4/CHANGELOG.md'
text = open(path, encoding='utf-8').read()

def is_version(t):
    return bool(t) and t[0].isdigit() and ' ' not in t

sections, cur, members = {}, None, False
for raw in text.splitlines():
    t = raw.strip()
    if t.lower() == '<!-- members -->': members = True; continue
    if t.lower() == '<!-- /members -->': members = False; continue
    if members: continue
    if t.startswith('## '):
        head = t[3:].strip()
        if is_version(head):
            cur = sections.setdefault(head, []); continue
        if cur is not None:
            cur += ['', '### ' + head]; continue
    if cur is not None:
        cur.append(raw.rstrip())

body = '\n'.join(sections.get(version, [])).split('\nPrototype, not for distribution.')[0].strip()
body = re.sub(r'\n{3,}', '\n\n', body)
intro = ('Installed copies of version 3 offer to update to it by themselves: your settings, levels, coins and license come with you, '
         'and version 3 is put back if anything goes wrong.')
files = ('**Download:** Good-Boy-4-Setup.exe installs Good Boy. Good-Boy-4.exe is the same program without an installer '
         '(used by the update from version 3 and by web hosts), and Good-Boy-4-no-window.exe is for web hosts.')
out = [f'# Good Boy {version}', '', intro, '', '## What changed', '', body or 'See v4/CHANGELOG.md.', '', files]
print('\n'.join(out))

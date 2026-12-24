#!/usr/bin/env python3
# Good Boy release notes from v4/CHANGELOG.md: python3 v4-notes.py 4.1.0 > notes.md
# The version's own notes in the update log layout (docs/WHATS-NEW-LAYOUT.md), the members-only summary left out.
import os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from importlib import import_module
no_mentions = import_module('no-mentions').no_mentions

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
# the update's name and tagline (comment lines) go under the version heading; sections become ## headings
name = re.search(r'<!--\s*name:\s*(.+?)\s*-->', body)
tagline = re.search(r'<!--\s*tagline:\s*(.+?)\s*-->', body)
body = re.sub(r'^<!--.*?-->\s*$', '', body, flags=re.M)
body = re.sub(r'^### ', '## ', body, flags=re.M)
body = re.sub(r'\n{3,}', '\n\n', body).strip()
files = ('**Download:** Good-Boy-4-Setup.exe installs Good Boy. Good-Boy-4.exe is the same program without an installer '
         '(for web hosts), and Good-Boy-4-no-window.exe is for web hosts.')
out = [f'# {version}' + (f': {name.group(1)}' if name else '')]
if tagline:
    out += ['', tagline.group(1)]
out += ['', body or 'See v4/CHANGELOG.md.', '', files]
# no @word may link to a GitHub account (it would show up under Contributors)
print(no_mentions('\n'.join(out)))

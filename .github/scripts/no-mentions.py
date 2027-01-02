#!/usr/bin/env python3
# Puts every @word of release notes in code marks (`@everyone`), so GitHub doesn't read it as a person: it would link
# that account and list it under the release's Contributors. Words already in code marks are left alone.
# As a filter: python3 no-mentions.py < notes.md > clean.md, or import it and call no_mentions(text).
import re, sys

def no_mentions(text):
    parts = re.split(r'(`[^`\n]*`)', text)
    for i in range(0, len(parts), 2):
        parts[i] = re.sub(r'(?<![`\w])@([A-Za-z][A-Za-z0-9_-]*)', r'`@\1`', parts[i])
    return ''.join(parts)

if __name__ == '__main__':
    sys.stdout.write(no_mentions(sys.stdin.read()))

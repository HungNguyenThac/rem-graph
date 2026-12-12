"""Check the nine approved prerendered pages without a running JS client."""

import argparse
from html.parser import HTMLParser
from pathlib import Path


class Page(HTMLParser):
    def __init__(self):
        super().__init__()
        self.lang = None
        self.links = set()
        self.noindex = False

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if tag == 'html':
            self.lang = attrs.get('lang')
        elif tag == 'a':
            self.links.add(attrs.get('href'))
        elif tag == 'meta' and attrs.get('name') == 'robots':
            self.noindex |= 'noindex' in attrs.get('content', '').lower()


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('dist', type=Path)
parser.add_argument('mode', choices=['preview', 'production'])
args = parser.parse_args()
locales = {'': 'en', '/zh': 'zh-CN', '/vi': 'vi'}
for prefix, lang in locales.items():
    for route in ['/', '/docs/', '/docs/guide/install']:
        path = prefix + route
        file = args.dist / (path.lstrip('/') + ('index.html' if path.endswith('/') else '.html'))
        page = Page()
        page.feed(file.read_text(encoding='utf-8'))
        expected = {p + route for p in locales if p != prefix}
        if page.lang != lang or expected - page.links or page.noindex != (args.mode == 'preview'):
            raise SystemExit(f'{path}: lang={page.lang}, missing={expected-page.links}, noindex={page.noindex}')
print(f'OK: 9 pages ({args.mode}), language tags and reciprocal language links')

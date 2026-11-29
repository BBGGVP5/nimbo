"""Project news contracts: native About feed, shared parser, bundled fallback."""
from pathlib import Path
import json
import unittest

IOS = Path(__file__).resolve().parents[1]
ROOT = IOS.parent


def read(path):
    return (IOS / path).read_text(encoding='utf-8')


class ProjectNewsContracts(unittest.TestCase):
    def test_about_screen_renders_the_news_section_below_version(self):
        about = read('Nimbo/AboutView.swift')
        self.assertIn('ProjectNewsSectionView()', about)
        self.assertLess(about.index('NimboPlatformInfo.displayVersion'), about.index('ProjectNewsSectionView()'))

    def test_section_has_loading_error_and_empty_states(self):
        view = read('Nimbo/ProjectNewsSectionView.swift')
        for state in ('case .loading', 'case .failed', 'case .empty', 'case .loaded(let feed)'):
            self.assertIn(state, view)
        self.assertIn('Повторить', view)
        self.assertIn('Пока нет новостей', view)
        self.assertIn('Не удалось загрузить новости', view)
        self.assertIn('Link(destination: item.url)', view)

    def test_store_uses_shared_parser_cache_and_bundled_fallback(self):
        store = read('Nimbo/NimboProjectNews.swift')
        self.assertIn('ProjectNews.shared.isReleasesPayload', store)
        self.assertIn('ProjectNews.shared.parseReleases', store)
        self.assertIn('https://api.github.com/repos/BBGGVP5/nimbo/releases?per_page=10', store)
        self.assertIn('application/vnd.github+json', store)
        self.assertIn('User-Agent', store)
        self.assertIn('request.timeoutInterval = 8', store)
        self.assertIn('6 * 60 * 60 * 1000', store)
        self.assertIn('news-fallback', store)
        self.assertIn('nimbo-project-news.json', store)
        self.assertNotIn('token', store.lower())

    def test_bundled_fallback_is_packaged_and_matches_canonical(self):
        project = read('project.yml')
        self.assertIn('path: Resources/news-fallback.json', project)
        self.assertIn('buildPhase: resources', project)

        bundled = (IOS / 'Resources/news-fallback.json').read_bytes()
        canonical = (ROOT / 'news' / 'news-fallback.json').read_bytes()
        self.assertEqual(bundled, canonical)

        releases = json.loads(bundled.decode('utf-8'))
        self.assertGreaterEqual(len(releases), 5)
        for release in releases:
            self.assertTrue(release['html_url'].startswith('https://github.com/BBGGVP5/nimbo/'))
            self.assertFalse(release['draft'])
            self.assertRegex(release['tag_name'], r'^[vV]?\d+\.\d+')

    def test_no_secret_is_shipped_to_the_client(self):
        store = read('Nimbo/NimboProjectNews.swift')
        for word in ('api_key', 'apikey', 'client_secret', 'authorization'):
            self.assertNotIn(word, store.lower())


if __name__ == '__main__':
    unittest.main()

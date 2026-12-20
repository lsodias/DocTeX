"""Testes unitários offline para `scripts/daily_report.py`."""
from datetime import datetime, timedelta, timezone
import unittest

import daily_report as dr


class DailyReportTests(unittest.TestCase):
    def test_classifies_platforms_and_excludes_checksums_from_download_total(self):
        releases = [
            {
                "draft": False,
                "tag_name": "v0.1.0",
                "assets": [
                    {"name": "DocTeX_0.1.0_universal.dmg", "download_count": 5},
                    {"name": "DocTeX_0.1.0_x64-setup.exe", "download_count": 3},
                    {"name": "DocTeX_0.1.0_x64_en-US.msi", "download_count": 2},
                    {"name": "DocTeX_0.1.0_amd64.deb", "download_count": 4},
                    {"name": "doctex-cli-v0.1.0-macos-universal.tar.gz", "download_count": 6},
                    {"name": "SHA256SUMS.txt", "download_count": 99},
                ],
            },
            {
                "draft": True,
                "tag_name": "v0.2.0-draft",
                "assets": [{"name": "DocTeX_0.2.0_universal.dmg", "download_count": 10}],
            },
        ]

        summary = dr.summarize_releases(releases)
        self.assertEqual(summary["total_downloads"], 20)
        self.assertEqual(summary["by_platform"]["Desktop macOS"], 5)
        self.assertEqual(summary["by_platform"]["Desktop Windows"], 5)
        self.assertEqual(summary["by_platform"]["Desktop Linux"], 4)
        self.assertEqual(summary["by_platform"]["CLI (macOS)"], 6)
        self.assertNotIn("Checksums", summary["by_platform"])

    def test_filters_last_24h_and_escapes_html_in_issue_titles(self):
        now = datetime(2026, 12, 20, 2, 0, tzinfo=timezone.utc)
        since = now - timedelta(hours=24)
        items = [
            {"number": 1, "created_at": "2026-12-19T12:00:00Z"},
            {"number": 2, "created_at": "2026-12-18T12:00:00Z"},
        ]
        recent = dr.filter_recent_items(items, since)
        self.assertEqual([i["number"] for i in recent], [1])

        metrics = {
            "repo": "lsodias/DocTeX",
            "generated_at_brt": "19/12/2026 23:00 BRT",
            "date_brt": "19/12/2026",
            "stars": 12,
            "forks": 3,
            "watchers": 2,
            "open_issues_count": 1,
            "open_prs_count": 0,
            "releases": {"total_downloads": 20, "by_platform": {"Desktop macOS": 20}, "assets": []},
            "new_issues_24h": [
                {
                    "number": 50,
                    "title": "<script>alert(1)</script> Erro em tabela",
                    "url": "https://github.com/lsodias/DocTeX/issues/50",
                    "author": "alice",
                    "labels": ["bug"],
                }
            ],
            "new_prs_24h": [],
            "new_discussions_24h": [],
            "traffic": None,
        }

        subject = dr.build_subject(metrics)
        self.assertIn("20 downloads", subject)
        self.assertIn("12 estrelas", subject)
        html = dr.build_html_body(metrics)
        self.assertNotIn("<script>", html)
        self.assertIn("&lt;script&gt;", html)

    def test_rejects_insecure_smtp_ports(self):
        with self.assertRaises(ValueError):
            dr.send_email_smtp("smtp.example.com", 25, "u", "p", "to@example.com", "s", "t", "<p>h</p>")


if __name__ == "__main__":
    unittest.main()

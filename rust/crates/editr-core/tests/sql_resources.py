"""Exercise the core's SQL resources without a Rust installation."""
import sqlite3
import unittest
from pathlib import Path

SQL = Path(__file__).resolve().parents[1] / "resources" / "sql"


class SearchIndexTest(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.addCleanup(self.db.close)
        schema = (SQL / "schema.sql").read_text()
        self.db.executescript(schema)
        self.db.executescript(schema)
        self.query = (SQL / "search.sql").read_text()
        self.db.executemany(
            "INSERT INTO notes(path,title,note_type,updated,summary,tags,body) "
            "VALUES (?,?,?,'2026-11-24','','','')",
            [("projects/prism.md", "Prism", "project"),
             ("knowledge/optics.md", "Optics", "knowledge"),
             ("profile/core.md", "Core profile", "profile"),
             ("projects/case.md", "Case competition", "project")],
        )
        self.db.executemany(
            "INSERT INTO statements(path,line,title,heading,sub,text,key,level) "
            "VALUES (?,?,?,?,NULL,?,?,?)",
            [("projects/prism.md", 5, "Prism", "", "Optical measurements", "a", 0),
             ("knowledge/optics.md", 7, "Optics", "Basics", "Rotate the prism", "b", 0),
             ("profile/core.md", 9, "Core profile", "Hobbies & interests",
              "Builds Pokémon teams for tournaments", "c", 0),
             ("profile/core.md", 12, "Core profile", "Relationships",
              "Sister works as a surgeon", "d", 1),
             ("projects/case.md", 6, "Case competition", "Overview",
              "Captained Team 7 in the case competition", "e", 0)],
        )
        self.db.commit()

    def search(self, query, kind=None, limit=10, level=2):
        return self.db.execute(self.query, {
            "query": query, "note_type": kind, "result_limit": limit, "max_level": level,
        }).fetchall()

    def test_rank_filter_snippet_and_limit(self):
        self.assertEqual(self.search('"prism"*', limit=1)[0][0], "projects/prism.md")
        rows = self.search('"prism"*', "knowledge")
        self.assertEqual(len(rows), 1)
        self.assertIn("[prism]", rows[0][3])
        self.assertEqual(rows[0][4:7], ("Basics", None, 7))

    def test_statements_rank_ahead_of_partial_matches(self):
        rows = self.search('"team"* OR "13"* OR "case"* OR "competition"*')
        self.assertEqual(rows[0][7], "Captained Team 7 in the case competition")
        self.assertEqual(rows[-1][0], "profile/core.md")

    def test_sensitivity_level(self):
        self.assertFalse(self.search('"surgeon"*', level=0))
        self.assertTrue(self.search('"surgeon"*', level=1))

    def test_update_delete_and_rollback(self):
        self.db.execute("UPDATE statements SET text='Mirror alignment' WHERE key='a'")
        self.assertFalse(self.search('"optical"*', "project"))
        self.assertTrue(self.search('"mirror"*'))
        self.db.execute("DELETE FROM statements WHERE key='a'")
        self.assertFalse(self.search('"mirror"*'))
        self.db.rollback()
        self.assertTrue(self.search('"optical"*', "project"))
        self.assertFalse(self.search('"mirror"*'))
        self.db.execute(
            "INSERT INTO statement_search(statement_search, rank) VALUES ('integrity-check', 1)"
        )


if __name__ == "__main__":
    unittest.main()
